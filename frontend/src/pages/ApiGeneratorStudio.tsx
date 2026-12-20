import React, { useCallback, useEffect, useState } from 'react';
import { Code2, Play, Plus, Trash2 } from 'lucide-react';
import { apiRequest } from '../lib/api';
import { useTestMode } from '../lib/testMode';

const ALL_METHODS = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'OPTIONS', 'HEAD', 'TRACE'];
const AUTH_SCHEMES = ['none', 'basic', 'api_key', 'bearer', 'oauth2', 'digest', 'hmac', 'cookie', 'mtls', 'any'];
const RESPONSE_FORMATS = ['json', 'xml', 'text', 'csv', 'binary', 'echo'];

interface DynamicEndpoint {
  id: string;
  namespace: string;
  slug: string;
  mock_url: string;
  name: string;
  allowed_methods: string[];
  auth_type: string;
  response_format: string;
  status_code: number;
  latency_ms: number;
  stateful_crud: boolean;
  enabled: boolean;
}

export const ApiGeneratorStudio: React.FC = () => {
  const { namespace, theme, pushToast, jwtToken, apiKey } = useTestMode();

  // Generator state
  const [endpoints, setEndpoints] = useState<DynamicEndpoint[]>([]);
  const [slug, setSlug] = useState('practice-orders');
  const [name, setName] = useState('Practice Orders Endpoint');
  const [selectedMethods, setSelectedMethods] = useState<string[]>([...ALL_METHODS]);
  const [authType, setAuthType] = useState('none');
  const [responseFormat, setResponseFormat] = useState('json');
  const [statusCode, setStatusCode] = useState(200);
  const [latencyMs, setLatencyMs] = useState(0);
  const [statefulCrud, setStatefulCrud] = useState(true);
  const [templateJson, setTemplateJson] = useState('{\n  "service": "testpod",\n  "ok": true\n}');

  // Runner state
  const [runMethod, setRunMethod] = useState('POST');
  const [runUrl, setRunUrl] = useState('/api/v1/methods');
  const [runAuth, setRunAuth] = useState('none');
  const [runAccept, setRunAccept] = useState('application/json');
  const [bodyType, setBodyType] = useState<'none' | 'json' | 'xml' | 'text' | 'form' | 'multipart' | 'binary'>('json');
  const [bodyText, setBodyText] = useState('{\n  "orderId": 1042,\n  "status": "pending"\n}');
  const [runFile, setRunFile] = useState<File | null>(null);
  const [runResult, setRunResult] = useState<{
    status: number;
    durationMs: number;
    headers: Record<string, string>;
    bodyText: string;
  } | null>(null);
  const [snippetMode, setSnippetMode] = useState<'curl' | 'playwright' | 'k6'>('curl');

  const loadEndpoints = useCallback(async () => {
    const res = await apiRequest<DynamicEndpoint[]>('/api/v1/generator/endpoints', { namespace });
    if (res.ok && res.data) setEndpoints(res.data);
  }, [namespace]);

  useEffect(() => {
    loadEndpoints();
  }, [loadEndpoints]);

  const handleCreateEndpoint = async (e: React.FormEvent) => {
    e.preventDefault();
    let parsedTemplate: unknown = { message: 'ok' };
    try {
      parsedTemplate = JSON.parse(templateJson);
    } catch {
      pushToast('Response template must be valid JSON', 'error');
      return;
    }
    const res = await apiRequest<DynamicEndpoint>('/api/v1/generator/endpoints', {
      method: 'POST',
      namespace,
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        slug,
        name,
        allowed_methods: selectedMethods,
        auth_type: authType,
        response_format: responseFormat,
        status_code: Number(statusCode),
        latency_ms: Number(latencyMs),
        stateful_crud: statefulCrud,
        response_template: parsedTemplate,
        enabled: true,
      }),
    });
    if (res.ok && res.data) {
      pushToast(`Endpoint saved at ${res.data.mock_url}`, 'success');
      setRunUrl(res.data.mock_url);
      loadEndpoints();
    } else {
      pushToast('Failed to create endpoint', 'error', res.bodyText);
    }
  };

  const executeRequest = async () => {
    const hdrs: Record<string, string> = { Accept: runAccept };

    // Apply body
    let body: BodyInit | null = null;
    const hasBodyMethod = !['GET', 'HEAD', 'OPTIONS', 'TRACE'].includes(runMethod);
    let rawForHmac = '';

    if (hasBodyMethod && bodyType !== 'none') {
      if (bodyType === 'json') {
        hdrs['Content-Type'] = 'application/json';
        body = bodyText;
        rawForHmac = bodyText;
      } else if (bodyType === 'xml') {
        hdrs['Content-Type'] = 'application/xml';
        body = bodyText;
        rawForHmac = bodyText;
      } else if (bodyType === 'text') {
        hdrs['Content-Type'] = 'text/plain';
        body = bodyText;
        rawForHmac = bodyText;
      } else if (bodyType === 'form') {
        hdrs['Content-Type'] = 'application/x-www-form-urlencoded';
        body = bodyText;
        rawForHmac = bodyText;
      } else if (bodyType === 'multipart') {
        const fd = new FormData();
        fd.append('payload', bodyText);
        if (runFile) fd.append('file', runFile, runFile.name);
        body = fd;
      } else if (bodyType === 'binary') {
        hdrs['Content-Type'] = 'application/octet-stream';
        hdrs['X-Filename'] = runFile?.name || 'raw-upload.bin';
        body = runFile ? await runFile.arrayBuffer() : new TextEncoder().encode(bodyText);
      }
    }

    // Apply auth
    if (runAuth === 'basic') {
      hdrs['Authorization'] = `Basic ${btoa('tester:TestPod@123')}`;
    } else if (runAuth === 'api_key') {
      hdrs['X-API-Key'] = apiKey || 'tpk_demo_testpod_key_2026';
    } else if (runAuth === 'bearer') {
      if (!jwtToken) {
        pushToast('No JWT cached — log in first on Auth Lab or using tester account', 'warning');
      }
      hdrs['Authorization'] = `Bearer ${jwtToken}`;
    } else if (runAuth === 'hmac') {
      const signRes = await apiRequest<{ x_timestamp: string; x_signature_256: string }>(
        '/api/v1/auth/hmac-sign',
        {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ method: runMethod, path: runUrl, body: rawForHmac }),
        }
      );
      if (signRes.ok && signRes.data) {
        hdrs['X-Timestamp'] = signRes.data.x_timestamp;
        hdrs['X-Signature-256'] = signRes.data.x_signature_256;
      }
    }

    const res = await apiRequest(runUrl, {
      method: runMethod,
      namespace,
      headers: hdrs,
      body,
    });

    setRunResult({
      status: res.status,
      durationMs: res.durationMs,
      headers: res.headers,
      bodyText: res.bodyText || `(empty body — HTTP ${res.status})`,
    });
  };

  const fullUrl = `${window.location.origin}${runUrl}`;
  const snippetCode =
    snippetMode === 'curl'
      ? `curl -k -X ${runMethod} "${fullUrl}" \\\n  -H "X-Test-Namespace: ${namespace}" \\\n  -H "Accept: ${runAccept}"${
          runAuth === 'api_key'
            ? ` \\\n  -H "X-API-Key: ${apiKey}"`
            : runAuth === 'basic'
            ? ` \\\n  -u tester:TestPod@123`
            : runAuth === 'bearer'
            ? ` \\\n  -H "Authorization: Bearer <TOKEN>"`
            : ''
        }${
          bodyType === 'json'
            ? ` \\\n  -H "Content-Type: application/json" \\\n  -d '${bodyText.replace(/\n/g, ' ')}'`
            : ''
        }`
      : snippetMode === 'playwright'
      ? `const res = await request.fetch('${fullUrl}', {\n  method: '${runMethod}',\n  headers: {\n    'X-Test-Namespace': '${namespace}',\n    'Accept': '${runAccept}'\n  }${
          bodyType === 'json' ? `,\n  data: ${bodyText}` : ''
        }\n});\nexpect(res.status()).toBeLessThan(400);`
      : `import http from 'k6/http';\nimport { check } from 'k6';\nexport default function () {\n  const res = http.request('${runMethod}', '${fullUrl}', ${
          bodyType === 'json' ? JSON.stringify(bodyText) : 'null'
        }, {\n    headers: { 'X-Test-Namespace': '${namespace}', 'X-Load-Test-Bypass': 'testpod-load-bypass-token' }\n  });\n  check(res, { 'status < 400': (r) => r.status < 400 });\n}`;

  const cardClass =
    theme === 'dark' ? 'bg-slate-900/60 border-slate-800' : 'bg-white border-slate-200';
  const inputClass =
    theme === 'dark'
      ? 'bg-slate-950 border-slate-700 text-slate-100'
      : 'bg-white border-slate-300 text-slate-900';

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-bold">Dynamic REST Endpoint Generator &amp; Runner</h1>
        <p className="text-sm text-slate-400 mt-1">
          Generate live Postgres-backed REST endpoints supporting GET, POST, PUT, PATCH, DELETE, OPTIONS, HEAD, TRACE, every auth scheme, and JSON/XML/Text/CSV/Multipart/Binary payloads.
        </p>
      </div>

      <div className="grid grid-cols-1 xl:grid-cols-2 gap-6">
        {/* Left: Endpoint Builder */}
        <div className="space-y-4">
          <form onSubmit={handleCreateEndpoint} className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
            <h2 className="font-semibold text-base">1. Generate Custom REST Endpoint</h2>
            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="block text-xs mb-1">Slug (`/mock/{namespace}/...`)</label>
                <input
                  data-testid="gen-slug-input"
                  value={slug}
                  onChange={(e) => setSlug(e.target.value)}
                  className={`w-full px-3 py-1.5 rounded-lg border text-xs font-mono ${inputClass}`}
                  required
                />
              </div>
              <div>
                <label className="block text-xs mb-1">Endpoint Name</label>
                <input
                  data-testid="gen-name-input"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  className={`w-full px-3 py-1.5 rounded-lg border text-xs ${inputClass}`}
                  required
                />
              </div>
            </div>

            <div>
              <span className="block text-xs mb-1.5">Allowed HTTP Methods</span>
              <div className="flex flex-wrap gap-1.5">
                {ALL_METHODS.map((m) => {
                  const active = selectedMethods.includes(m);
                  return (
                    <button
                      key={m}
                      type="button"
                      data-testid={`gen-method-${m}`}
                      onClick={() =>
                        setSelectedMethods((prev) =>
                          active ? prev.filter((x) => x !== m) : [...prev, m]
                        )
                      }
                      className={`px-2 py-1 rounded text-[11px] font-mono border ${
                        active
                          ? 'bg-indigo-600 border-indigo-500 text-white'
                          : 'border-slate-700 text-slate-400'
                      }`}
                    >
                      {m}
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="grid grid-cols-2 md:grid-cols-4 gap-2">
              <div>
                <label className="block text-xs mb-1">Auth Scheme</label>
                <select
                  data-testid="gen-auth-select"
                  value={authType}
                  onChange={(e) => setAuthType(e.target.value)}
                  className={`w-full px-2 py-1.5 rounded border text-xs ${inputClass}`}
                >
                  {AUTH_SCHEMES.map((a) => (
                    <option key={a} value={a}>{a}</option>
                  ))}
                </select>
              </div>
              <div>
                <label className="block text-xs mb-1">Response Format</label>
                <select
                  data-testid="gen-format-select"
                  value={responseFormat}
                  onChange={(e) => setResponseFormat(e.target.value)}
                  className={`w-full px-2 py-1.5 rounded border text-xs ${inputClass}`}
                >
                  {RESPONSE_FORMATS.map((f) => (
                    <option key={f} value={f}>{f}</option>
                  ))}
                </select>
              </div>
              <div>
                <label className="block text-xs mb-1">Status Code</label>
                <input
                  data-testid="gen-status-input"
                  type="number"
                  value={statusCode}
                  onChange={(e) => setStatusCode(Number(e.target.value))}
                  className={`w-full px-2 py-1.5 rounded border text-xs ${inputClass}`}
                />
              </div>
              <div>
                <label className="block text-xs mb-1">Latency (ms)</label>
                <input
                  data-testid="gen-latency-input"
                  type="number"
                  value={latencyMs}
                  onChange={(e) => setLatencyMs(Number(e.target.value))}
                  className={`w-full px-2 py-1.5 rounded border text-xs ${inputClass}`}
                />
              </div>
            </div>

            <label className="flex items-center gap-2 text-xs cursor-pointer">
              <input
                type="checkbox"
                data-testid="gen-stateful-checkbox"
                checked={statefulCrud}
                onChange={(e) => setStatefulCrud(e.target.checked)}
              />
              Stateful PostgreSQL CRUD mode (POST saves record, GET lists/fetches, PUT/PATCH updates, DELETE removes)
            </label>

            <div>
              <label className="block text-xs mb-1">Response Template (JSON, used in stateless mode)</label>
              <textarea
                data-testid="gen-template-textarea"
                rows={3}
                value={templateJson}
                onChange={(e) => setTemplateJson(e.target.value)}
                className={`w-full px-3 py-2 rounded-lg border text-xs font-mono ${inputClass}`}
              />
            </div>

            <button
              type="submit"
              data-testid="btn-save-endpoint"
              className="px-4 py-2 rounded-lg bg-emerald-600 text-white text-xs font-semibold flex items-center gap-1.5 hover:bg-emerald-500"
            >
              <Plus className="w-4 h-4" /> Save &amp; Deploy Endpoint
            </button>
          </form>

          {/* Registered Endpoints */}
          <div className={`rounded-xl border p-4 space-y-2 ${cardClass}`}>
            <h3 className="text-sm font-semibold">Registered Endpoints ({endpoints.length})</h3>
            <div className="divide-y divide-slate-800 max-h-60 overflow-y-auto text-xs">
              {endpoints.map((ep) => (
                <div key={ep.id} className="py-2 flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="font-mono text-indigo-400 truncate">{ep.mock_url}</div>
                    <div className="text-[11px] text-slate-400">
                      {ep.name} • auth: <strong>{ep.auth_type}</strong> • fmt: <strong>{ep.response_format}</strong> •{' '}
                      {ep.stateful_crud ? 'Stateful CRUD' : `HTTP ${ep.status_code}`}
                    </div>
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    <button
                      type="button"
                      onClick={() => setRunUrl(ep.mock_url)}
                      className="px-2 py-1 rounded bg-slate-800 hover:bg-slate-700 text-xs"
                    >
                      Test
                    </button>
                    <button
                      type="button"
                      onClick={async () => {
                        await apiRequest(`/api/v1/generator/endpoints/${ep.id}`, {
                          method: 'DELETE',
                          namespace,
                        });
                        loadEndpoints();
                      }}
                      className="text-rose-400"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </div>

        {/* Right: Live API Request Runner */}
        <div className="space-y-4">
          <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
            <h2 className="font-semibold text-base">2. Live API Request Runner</h2>

            <div className="flex gap-2">
              <select
                data-testid="runner-method-select"
                value={runMethod}
                onChange={(e) => setRunMethod(e.target.value)}
                className={`px-2.5 py-1.5 rounded-lg border text-xs font-mono font-bold ${inputClass}`}
              >
                {ALL_METHODS.map((m) => (
                  <option key={m} value={m}>{m}</option>
                ))}
              </select>
              <input
                data-testid="runner-url-input"
                value={runUrl}
                onChange={(e) => setRunUrl(e.target.value)}
                className={`flex-1 px-3 py-1.5 rounded-lg border text-xs font-mono ${inputClass}`}
              />
              <button
                type="button"
                data-testid="btn-runner-send"
                onClick={executeRequest}
                className="px-4 py-1.5 rounded-lg bg-indigo-600 text-white text-xs font-semibold flex items-center gap-1"
              >
                <Play className="w-3.5 h-3.5" /> Send
              </button>
            </div>

            <div className="grid grid-cols-3 gap-2">
              <div>
                <label className="block text-xs mb-1">Auth Injection</label>
                <select
                  data-testid="runner-auth-select"
                  value={runAuth}
                  onChange={(e) => setRunAuth(e.target.value)}
                  className={`w-full px-2 py-1.5 rounded border text-xs ${inputClass}`}
                >
                  <option value="none">None</option>
                  <option value="basic">Basic (tester)</option>
                  <option value="api_key">API Key (X-API-Key)</option>
                  <option value="bearer">Bearer JWT</option>
                  <option value="hmac">HMAC-SHA256</option>
                  <option value="cookie">Browser Cookie</option>
                </select>
              </div>
              <div>
                <label className="block text-xs mb-1">Body Format</label>
                <select
                  data-testid="runner-bodytype-select"
                  value={bodyType}
                  onChange={(e) => setBodyType(e.target.value as typeof bodyType)}
                  className={`w-full px-2 py-1.5 rounded border text-xs ${inputClass}`}
                >
                  <option value="none">None</option>
                  <option value="json">Raw JSON</option>
                  <option value="xml">Raw XML</option>
                  <option value="text">Raw Text</option>
                  <option value="form">Form URL-Encoded</option>
                  <option value="multipart">Multipart Form+File</option>
                  <option value="binary">Binary Octet-Stream</option>
                </select>
              </div>
              <div>
                <label className="block text-xs mb-1">Accept Header</label>
                <select
                  data-testid="runner-accept-select"
                  value={runAccept}
                  onChange={(e) => setRunAccept(e.target.value)}
                  className={`w-full px-2 py-1.5 rounded border text-xs ${inputClass}`}
                >
                  <option value="application/json">application/json</option>
                  <option value="application/xml">application/xml</option>
                  <option value="text/plain">text/plain</option>
                  <option value="text/csv">text/csv</option>
                  <option value="application/octet-stream">application/octet-stream</option>
                </select>
              </div>
            </div>

            {bodyType !== 'none' && (
              <div className="space-y-2">
                {(bodyType === 'multipart' || bodyType === 'binary') && (
                  <input
                    type="file"
                    data-testid="runner-file-input"
                    onChange={(e) => setRunFile(e.target.files?.[0] || null)}
                    className="text-xs"
                  />
                )}
                <textarea
                  data-testid="runner-body-textarea"
                  rows={5}
                  value={bodyText}
                  onChange={(e) => setBodyText(e.target.value)}
                  className={`w-full px-3 py-2 rounded-lg border text-xs font-mono ${inputClass}`}
                  placeholder={
                    bodyType === 'xml'
                      ? '<order><id>1042</id></order>'
                      : bodyType === 'form'
                      ? 'key=value&env=qa'
                      : 'Request payload...'
                  }
                />
              </div>
            )}

            {/* Response Viewer */}
            {runResult && (
              <div className="space-y-2 pt-2 border-t border-slate-800">
                <div className="flex items-center justify-between text-xs font-mono">
                  <span>
                    Status:{' '}
                    <strong
                      data-testid="runner-response-status"
                      className={
                        runResult.status < 400 ? 'text-emerald-400' : 'text-rose-400'
                      }
                    >
                      {runResult.status}
                    </strong>
                  </span>
                  <span className="text-slate-400">{runResult.durationMs} ms</span>
                </div>
                <pre
                  data-testid="runner-response-body"
                  className="p-3 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono overflow-auto max-h-56 text-emerald-300"
                >
                  {runResult.bodyText}
                </pre>
              </div>
            )}
          </div>

          {/* Code Snippets */}
          <div className={`rounded-xl border p-4 space-y-2 ${cardClass}`}>
            <div className="flex items-center justify-between">
              <div className="text-xs font-semibold flex items-center gap-1.5">
                <Code2 className="w-4 h-4 text-cyan-400" /> Export Script Snippet
              </div>
              <div className="flex gap-1 text-[11px]">
                {(['curl', 'playwright', 'k6'] as const).map((m) => (
                  <button
                    key={m}
                    type="button"
                    onClick={() => setSnippetMode(m)}
                    className={`px-2 py-0.5 rounded uppercase ${
                      snippetMode === m ? 'bg-cyan-600 text-white' : 'bg-slate-800 text-slate-400'
                    }`}
                  >
                    {m}
                  </button>
                ))}
              </div>
            </div>
            <pre className="p-3 rounded-lg bg-slate-950 border border-slate-800 text-[11px] font-mono overflow-x-auto text-slate-300">
              {snippetCode}
            </pre>
          </div>
        </div>
      </div>
    </div>
  );
};

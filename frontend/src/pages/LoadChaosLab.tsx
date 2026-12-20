import React, { useCallback, useEffect, useRef, useState } from 'react';
import { Activity, Radio, RefreshCw, Trash2, Zap } from 'lucide-react';
import { apiRequest } from '../lib/api';
import { useTestMode } from '../lib/testMode';

interface AuditLog {
  id: number;
  method: string;
  path: string;
  auth_scheme: string;
  status_code: number;
  duration_ms: number;
  created_at: string;
}

export const LoadChaosLab: React.FC = () => {
  const { namespace, theme, pushToast } = useTestMode();

  const [chaosOut, setChaosOut] = useState<string>('Run a chaos or status probe above.');
  const [sseEvents, setSseEvents] = useState<string[]>([]);
  const [sseRunning, setSseRunning] = useState(false);
  const sseRef = useRef<EventSource | null>(null);

  const [wsConnected, setWsConnected] = useState(false);
  const [wsInput, setWsInput] = useState('Ping WebSocket server');
  const [wsLog, setWsLog] = useState<string[]>([]);
  const wsRef = useRef<WebSocket | null>(null);

  const [logs, setLogs] = useState<AuditLog[]>([]);

  const loadLogs = useCallback(async () => {
    const res = await apiRequest<AuditLog[]>(
      `/api/v1/analytics/logs?namespace=${encodeURIComponent(namespace)}&limit=25`
    );
    if (res.ok && res.data) setLogs(res.data);
  }, [namespace]);

  useEffect(() => {
    loadLogs();
    return () => {
      sseRef.current?.close();
      wsRef.current?.close();
    };
  }, [loadLogs]);

  const toggleSse = () => {
    if (sseRunning) {
      sseRef.current?.close();
      sseRef.current = null;
      setSseRunning(false);
      return;
    }
    const es = new EventSource('/api/v1/stream/sse');
    sseRef.current = es;
    setSseRunning(true);
    es.addEventListener('tick', (ev) => {
      setSseEvents((prev) => [ev.data, ...prev.slice(0, 5)]);
    });
    es.onerror = () => {
      es.close();
      setSseRunning(false);
    };
  };

  const toggleWs = () => {
    if (wsConnected) {
      wsRef.current?.close();
      wsRef.current = null;
      setWsConnected(false);
      return;
    }
    const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const ws = new WebSocket(`${proto}//${window.location.host}/api/v1/ws`);
    wsRef.current = ws;
    ws.onopen = () => setWsConnected(true);
    ws.onclose = () => setWsConnected(false);
    ws.onmessage = (ev) => {
      setWsLog((prev) => [ev.data, ...prev.slice(0, 6)]);
    };
  };

  const cardClass =
    theme === 'dark' ? 'bg-slate-900/60 border-slate-800' : 'bg-white border-slate-200';
  const inputClass =
    theme === 'dark'
      ? 'bg-slate-950 border-slate-700 text-slate-100'
      : 'bg-white border-slate-300 text-slate-900';

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-bold">Load Testing, Chaos Engineering, SSE &amp; WebSockets</h1>
        <p className="text-sm text-slate-400 mt-1">
          Simulate HTTP status codes, bounded latency, flaky failures, large payloads, real-time SSE &amp; WebSockets, and inspect Postgres request audit logs.
        </p>
      </div>

      {/* Chaos Probes */}
      <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
        <h2 className="font-semibold text-base flex items-center gap-2">
          <Zap className="w-4 h-4 text-amber-400" /> Chaos &amp; Status Code Generators
        </h2>
        <div className="flex flex-wrap gap-2">
          {[200, 201, 204, 400, 401, 404, 429, 500, 503].map((code) => (
            <button
              key={code}
              type="button"
              data-testid={`chaos-status-${code}`}
              onClick={async () => {
                const res = await apiRequest(`/api/v1/status/${code}`, { namespace });
                setChaosOut(`HTTP ${res.status} (${res.durationMs}ms): ${res.bodyText}`);
              }}
              className="px-2.5 py-1 rounded border border-slate-700 text-xs font-mono hover:bg-slate-800"
            >
              /status/{code}
            </button>
          ))}
          <button
            type="button"
            data-testid="chaos-delay-800"
            onClick={async () => {
              const res = await apiRequest('/api/v1/chaos/delay/800', { namespace });
              setChaosOut(`Delay probe (${res.durationMs}ms): ${res.bodyText}`);
            }}
            className="px-2.5 py-1 rounded bg-indigo-600 text-white text-xs font-mono"
          >
            /delay/800ms
          </button>
          <button
            type="button"
            data-testid="chaos-flaky"
            onClick={async () => {
              const res = await apiRequest('/api/v1/chaos/flaky?fail_rate=0.5', { namespace });
              setChaosOut(`Flaky 50% (HTTP ${res.status}): ${res.bodyText}`);
            }}
            className="px-2.5 py-1 rounded bg-amber-600 text-white text-xs font-mono"
          >
            /flaky?fail_rate=0.5
          </button>
          <button
            type="button"
            data-testid="chaos-large-128"
            onClick={async () => {
              const res = await apiRequest('/api/v1/chaos/large/128', { namespace });
              setChaosOut(`Large 128KB payload: ${res.bodyText.length} chars in ${res.durationMs}ms`);
            }}
            className="px-2.5 py-1 rounded bg-emerald-600 text-white text-xs font-mono"
          >
            /large/128kb
          </button>
        </div>
        <pre
          data-testid="chaos-probe-output"
          className="p-3 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono overflow-x-auto text-cyan-300"
        >
          {chaosOut}
        </pre>
      </div>

      {/* SSE + WebSockets */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
          <div className="flex items-center justify-between">
            <h2 className="font-semibold text-base flex items-center gap-2">
              <Radio className="w-4 h-4 text-emerald-400" /> Server-Sent Events (`/api/v1/stream/sse`)
            </h2>
            <button
              type="button"
              data-testid="btn-toggle-sse"
              onClick={toggleSse}
              className={`px-3 py-1 rounded text-xs font-medium ${
                sseRunning ? 'bg-rose-600 text-white' : 'bg-emerald-600 text-white'
              }`}
            >
              {sseRunning ? 'Stop SSE' : 'Start SSE Stream'}
            </button>
          </div>
          <div data-testid="sse-events-box" className="p-3 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono h-36 overflow-y-auto space-y-1">
            {sseEvents.length === 0 ? 'Click Start SSE Stream...' : sseEvents.map((e, i) => <div key={i}>{e}</div>)}
          </div>
        </div>

        <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
          <div className="flex items-center justify-between">
            <h2 className="font-semibold text-base flex items-center gap-2">
              <Activity className="w-4 h-4 text-indigo-400" /> WebSocket Echo (`/api/v1/ws`)
            </h2>
            <button
              type="button"
              data-testid="btn-toggle-ws"
              onClick={toggleWs}
              className={`px-3 py-1 rounded text-xs font-medium ${
                wsConnected ? 'bg-rose-600 text-white' : 'bg-indigo-600 text-white'
              }`}
            >
              {wsConnected ? 'Disconnect' : 'Connect WS'}
            </button>
          </div>
          <div className="flex gap-2">
            <input
              data-testid="ws-message-input"
              value={wsInput}
              onChange={(e) => setWsInput(e.target.value)}
              className={`flex-1 px-2.5 py-1 rounded border text-xs ${inputClass}`}
            />
            <button
              type="button"
              data-testid="btn-ws-send"
              disabled={!wsConnected}
              onClick={() => wsRef.current?.send(wsInput)}
              className="px-3 py-1 rounded bg-indigo-600 text-white text-xs disabled:opacity-40"
            >
              Send
            </button>
          </div>
          <div data-testid="ws-log-box" className="p-3 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono h-24 overflow-y-auto space-y-1">
            {wsLog.length === 0 ? 'Connect and send a WebSocket frame...' : wsLog.map((m, i) => <div key={i}>{m}</div>)}
          </div>
        </div>
      </div>

      {/* Audit Logs & Namespace Isolation Purge */}
      <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="font-semibold text-base">Postgres Request Audit Logs (Namespace: {namespace})</h2>
          <div className="flex gap-2">
            <button
              type="button"
              data-testid="btn-refresh-logs"
              onClick={loadLogs}
              className="px-3 py-1 rounded border border-slate-700 text-xs flex items-center gap-1"
            >
              <RefreshCw className="w-3.5 h-3.5" /> Refresh
            </button>
            <button
              type="button"
              data-testid="btn-purge-namespace"
              onClick={async () => {
                await apiRequest(`/api/v1/namespaces/${encodeURIComponent(namespace)}`, {
                  method: 'DELETE',
                });
                pushToast(`Purged all isolated data in namespace "${namespace}"`, 'warning');
                loadLogs();
              }}
              className="px-3 py-1 rounded bg-rose-600 text-white text-xs flex items-center gap-1"
            >
              <Trash2 className="w-3.5 h-3.5" /> Purge Namespace Data
            </button>
          </div>
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-left text-xs font-mono">
            <thead className="border-b border-slate-800 text-slate-400">
              <tr>
                <th className="py-2">Method</th>
                <th className="py-2">Path</th>
                <th className="py-2">Auth</th>
                <th className="py-2">Status</th>
                <th className="py-2">Duration</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {logs.map((l) => (
                <tr key={l.id}>
                  <td className="py-1.5 font-bold text-indigo-400">{l.method}</td>
                  <td className="py-1.5">{l.path}</td>
                  <td className="py-1.5 text-slate-400">{l.auth_scheme}</td>
                  <td className={`py-1.5 ${l.status_code < 400 ? 'text-emerald-400' : 'text-rose-400'}`}>
                    {l.status_code}
                  </td>
                  <td className="py-1.5">{l.duration_ms.toFixed(2)} ms</td>
                </tr>
              ))}
              {logs.length === 0 && (
                <tr>
                  <td colSpan={5} className="py-4 text-center text-slate-400 font-sans">
                    No recorded requests in this namespace yet.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};

import React, { useEffect, useState } from 'react';
import { Key, Lock, ShieldCheck, Trash2 } from 'lucide-react';
import { apiRequest } from '../lib/api';
import { useTestMode } from '../lib/testMode';

interface ApiKeyItem {
  id: string;
  name: string;
  key_prefix: string;
  scopes: string[];
  revoked: boolean;
  created_at: string;
}

export const AuthSecurityLab: React.FC = () => {
  const { theme, pushToast, jwtToken, setJwtToken, apiKey, setApiKey } = useTestMode();

  // Form / JWT Auth
  const [identifier, setIdentifier] = useState('tester');
  const [password, setPassword] = useState('TestPod@123');
  const [refreshToken, setRefreshToken] = useState('');
  const [authOutput, setAuthOutput] = useState<string>('Ready to test authentication flows.');

  // API Keys
  const [apiKeys, setApiKeys] = useState<ApiKeyItem[]>([]);
  const [newKeyName, setNewKeyName] = useState('ci-playwright-key');
  const [createdKeyRaw, setCreatedKeyRaw] = useState('');

  // OAuth2 PKCE
  const [pkceVerifier, setPkceVerifier] = useState('');
  const [pkceChallenge, setPkceChallenge] = useState('');
  const [oauthCode, setOauthCode] = useState('');
  const [oauthAccessToken, setOauthAccessToken] = useState('');

  // Storage Inspector
  const [storageKey, setStorageKey] = useState('test_flag');
  const [storageVal, setStorageVal] = useState('enabled');
  const [storageDump, setStorageDump] = useState<string>('');
  const [idbValue, setIdbValue] = useState<string>('');

  const cardClass =
    theme === 'dark' ? 'bg-slate-900/60 border-slate-800' : 'bg-white border-slate-200';
  const inputClass =
    theme === 'dark'
      ? 'bg-slate-950 border-slate-700 text-slate-100'
      : 'bg-white border-slate-300 text-slate-900';

  const refreshStorageDump = () => {
    setStorageDump(
      JSON.stringify(
        {
          localStorageKeys: Object.keys(localStorage),
          sessionStorageKeys: Object.keys(sessionStorage),
          documentCookie: document.cookie || '(none visible to JS — HttpOnly cookies hidden)',
        },
        null,
        2
      )
    );
  };

  useEffect(() => {
    refreshStorageDump();
  }, []);

  const handleJwtLogin = async () => {
    const res = await apiRequest<{
      access_token: string;
      refresh_token: string;
      user: unknown;
    }>('/api/v1/auth/login', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ identifier, password }),
    });
    setAuthOutput(JSON.stringify({ status: res.status, data: res.data }, null, 2));
    if (res.ok && res.data) {
      setJwtToken(res.data.access_token);
      setRefreshToken(res.data.refresh_token);
      pushToast('JWT login succeeded', 'success');
    } else {
      pushToast('JWT login failed', 'error');
    }
  };

  const handleSessionLogin = async () => {
    const res = await apiRequest('/api/v1/auth/session/login', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ identifier, password }),
    });
    setAuthOutput(JSON.stringify({ status: res.status, data: res.data }, null, 2));
    refreshStorageDump();
    pushToast(res.ok ? 'HttpOnly session cookie set' : 'Session login failed', res.ok ? 'success' : 'error');
  };

  const testBasicFetch = async () => {
    const creds = btoa(`${identifier}:${password}`);
    const res = await apiRequest('/api/v1/auth/basic-challenge', {
      headers: { Authorization: `Basic ${creds}` },
    });
    setAuthOutput(JSON.stringify({ status: res.status, data: res.data }, null, 2));
  };

  const loadApiKeys = async () => {
    const hdrs: Record<string, string> = jwtToken
      ? { Authorization: `Bearer ${jwtToken}` }
      : { Authorization: `Basic ${btoa(`${identifier}:${password}`)}` };
    const res = await apiRequest<ApiKeyItem[]>('/api/v1/auth/api-keys', { headers: hdrs });
    if (res.ok && res.data) setApiKeys(res.data);
    else setAuthOutput(JSON.stringify({ status: res.status, data: res.data }, null, 2));
  };

  const createApiKey = async () => {
    const hdrs: Record<string, string> = {
      'Content-Type': 'application/json',
      ...(jwtToken
        ? { Authorization: `Bearer ${jwtToken}` }
        : { Authorization: `Basic ${btoa(`${identifier}:${password}`)}` }),
    };
    const res = await apiRequest<{ api_key: string }>('/api/v1/auth/api-keys', {
      method: 'POST',
      headers: hdrs,
      body: JSON.stringify({ name: newKeyName, scopes: ['read', 'write'] }),
    });
    if (res.ok && res.data) {
      setCreatedKeyRaw(res.data.api_key);
      setApiKey(res.data.api_key);
      pushToast('API key created & saved in Postgres', 'success');
      loadApiKeys();
    } else {
      setAuthOutput(JSON.stringify({ status: res.status, data: res.data }, null, 2));
    }
  };

  const revokeKey = async (id: string) => {
    const hdrs: Record<string, string> = jwtToken
      ? { Authorization: `Bearer ${jwtToken}` }
      : { Authorization: `Basic ${btoa(`${identifier}:${password}`)}` };
    await apiRequest(`/api/v1/auth/api-keys/${id}`, { method: 'DELETE', headers: hdrs });
    loadApiKeys();
  };

  const generatePkce = async () => {
    const raw = crypto.getRandomValues(new Uint8Array(32));
    const verifier = btoa(String.fromCharCode(...raw))
      .replace(/\+/g, '-')
      .replace(/\//g, '_')
      .replace(/=+$/, '');
    const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(verifier));
    const challenge = btoa(String.fromCharCode(...new Uint8Array(digest)))
      .replace(/\+/g, '-')
      .replace(/\//g, '_')
      .replace(/=+$/, '');
    setPkceVerifier(verifier);
    setPkceChallenge(challenge);
  };

  const runOAuthAuthorize = async () => {
    const res = await apiRequest<{ code: string }>('/oauth/authorize', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        client_id: 'testpod-public-pkce',
        redirect_uri: `${window.location.origin}/lab/auth`,
        scope: 'openid profile email api',
        state: 'pkce-state-123',
        code_challenge: pkceChallenge || undefined,
        code_challenge_method: pkceChallenge ? 'S256' : undefined,
        username_or_email: identifier,
        password,
      }),
    });
    setAuthOutput(JSON.stringify({ status: res.status, data: res.data }, null, 2));
    if (res.ok && res.data) {
      setOauthCode(res.data.code);
      pushToast('OAuth2 authorization code issued', 'success');
    }
  };

  const exchangeOAuthCode = async () => {
    const body = new URLSearchParams({
      grant_type: 'authorization_code',
      client_id: 'testpod-public-pkce',
      code: oauthCode,
      redirect_uri: `${window.location.origin}/lab/auth`,
      ...(pkceVerifier ? { code_verifier: pkceVerifier } : {}),
    });
    const res = await apiRequest<{ access_token: string }>('/oauth/token', {
      method: 'POST',
      headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
      body: body.toString(),
    });
    setAuthOutput(JSON.stringify({ status: res.status, data: res.data }, null, 2));
    if (res.ok && res.data) {
      setOauthAccessToken(res.data.access_token);
      pushToast('OAuth2 access token acquired', 'success');
    }
  };

  const testIndexedDb = () => {
    const req = indexedDB.open('testpod_db', 1);
    req.onupgradeneeded = () => {
      req.result.createObjectStore('kv');
    };
    req.onsuccess = () => {
      const db = req.result;
      const tx = db.transaction('kv', 'readwrite');
      tx.objectStore('kv').put({ ts: new Date().toISOString(), val: storageVal }, storageKey);
      tx.oncomplete = () => {
        const readTx = db.transaction('kv', 'readonly');
        const getReq = readTx.objectStore('kv').get(storageKey);
        getReq.onsuccess = () => setIdbValue(JSON.stringify(getReq.result));
      };
    };
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-bold">Authentication, OAuth2 &amp; Browser Storage Lab</h1>
        <p className="text-sm text-slate-400 mt-1">
          Practice HTTP Basic Auth prompts, Digest Auth, JWT Bearer tokens, HttpOnly Cookie Sessions, API Keys, OAuth2 + PKCE, and Browser Storage.
        </p>
      </div>

      {/* Credentials + Basic/Digest/JWT/Session */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
          <h2 className="font-semibold text-base flex items-center gap-2">
            <Lock className="w-4 h-4 text-indigo-400" /> Basic, Digest, JWT &amp; Session Auth
          </h2>

          <div className="grid grid-cols-2 gap-2">
            <div>
              <label className="block text-xs mb-1">Username / Email</label>
              <input
                data-testid="auth-identifier-input"
                value={identifier}
                onChange={(e) => setIdentifier(e.target.value)}
                className={`w-full px-3 py-1.5 rounded-lg border text-xs ${inputClass}`}
              />
            </div>
            <div>
              <label className="block text-xs mb-1">Password</label>
              <input
                data-testid="auth-password-input"
                type="password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                className={`w-full px-3 py-1.5 rounded-lg border text-xs ${inputClass}`}
              />
            </div>
          </div>

          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              data-testid="btn-jwt-login"
              onClick={handleJwtLogin}
              className="px-3 py-1.5 rounded-lg bg-indigo-600 text-white text-xs font-medium"
            >
              JWT Login
            </button>
            <button
              type="button"
              data-testid="btn-jwt-me"
              onClick={async () => {
                const res = await apiRequest('/api/v1/auth/me', {
                  headers: { Authorization: `Bearer ${jwtToken}` },
                });
                setAuthOutput(JSON.stringify({ status: res.status, data: res.data }, null, 2));
              }}
              className="px-3 py-1.5 rounded-lg border border-slate-700 text-xs"
            >
              Verify /me (Bearer)
            </button>
            <button
              type="button"
              data-testid="btn-jwt-refresh"
              onClick={async () => {
                const res = await apiRequest<{ access_token: string; refresh_token: string }>(
                  '/api/v1/auth/refresh',
                  {
                    method: 'POST',
                    headers: { 'Content-Type': 'application/json' },
                    body: JSON.stringify({ refresh_token: refreshToken }),
                  }
                );
                setAuthOutput(JSON.stringify({ status: res.status, data: res.data }, null, 2));
                if (res.ok && res.data) {
                  setJwtToken(res.data.access_token);
                  setRefreshToken(res.data.refresh_token);
                }
              }}
              className="px-3 py-1.5 rounded-lg border border-slate-700 text-xs"
            >
              Rotate Refresh Token
            </button>
            <button
              type="button"
              data-testid="btn-session-login"
              onClick={handleSessionLogin}
              className="px-3 py-1.5 rounded-lg bg-emerald-600 text-white text-xs font-medium"
            >
              Cookie Session Login
            </button>
            <button
              type="button"
              data-testid="btn-session-me"
              onClick={async () => {
                const res = await apiRequest('/api/v1/auth/session/me');
                setAuthOutput(JSON.stringify({ status: res.status, data: res.data }, null, 2));
              }}
              className="px-3 py-1.5 rounded-lg border border-slate-700 text-xs"
            >
              Check Session Cookie
            </button>
          </div>

          <div className="pt-2 border-t border-slate-800 flex flex-wrap gap-2">
            <a
              data-testid="link-native-basic-auth"
              href="/api/v1/auth/basic-challenge"
              target="_blank"
              rel="noreferrer"
              className="px-3 py-1.5 rounded-lg bg-amber-600 text-white text-xs font-medium"
            >
              Open Browser Basic Auth Prompt
            </a>
            <button
              type="button"
              data-testid="btn-basic-fetch"
              onClick={testBasicFetch}
              className="px-3 py-1.5 rounded-lg border border-slate-700 text-xs"
            >
              Test Basic Auth Header
            </button>
            <button
              type="button"
              data-testid="btn-digest-probe"
              onClick={async () => {
                const res = await apiRequest('/api/v1/auth/digest-challenge');
                setAuthOutput(
                  JSON.stringify(
                    {
                      status: res.status,
                      www_authenticate: res.headers['www-authenticate'],
                      data: res.data,
                    },
                    null,
                    2
                  )
                );
              }}
              className="px-3 py-1.5 rounded-lg border border-slate-700 text-xs"
            >
              Inspect Digest 401 Challenge
            </button>
          </div>
        </div>

        {/* OAuth2 + PKCE Flow */}
        <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
          <h2 className="font-semibold text-base flex items-center gap-2">
            <ShieldCheck className="w-4 h-4 text-emerald-400" /> OAuth 2.0 Authorization Code + PKCE
          </h2>
          <div className="text-xs text-slate-400">
            Client ID: <code className="text-indigo-300">testpod-public-pkce</code> • Discovery:{' '}
            <a href="/.well-known/openid-configuration" target="_blank" rel="noreferrer" className="underline text-cyan-400">
              /.well-known/openid-configuration
            </a>
          </div>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              data-testid="btn-oauth-pkce-gen"
              onClick={generatePkce}
              className="px-3 py-1.5 rounded-lg border border-slate-700 text-xs"
            >
              1. Generate PKCE (S256)
            </button>
            <button
              type="button"
              data-testid="btn-oauth-authorize"
              onClick={runOAuthAuthorize}
              className="px-3 py-1.5 rounded-lg bg-indigo-600 text-white text-xs"
            >
              2. Authorize &amp; Get Code
            </button>
            <button
              type="button"
              data-testid="btn-oauth-token"
              onClick={exchangeOAuthCode}
              disabled={!oauthCode}
              className="px-3 py-1.5 rounded-lg bg-emerald-600 text-white text-xs disabled:opacity-50"
            >
              3. Exchange Code for Token
            </button>
            <button
              type="button"
              data-testid="btn-oauth-userinfo"
              disabled={!oauthAccessToken}
              onClick={async () => {
                const res = await apiRequest('/oauth/userinfo', {
                  headers: { Authorization: `Bearer ${oauthAccessToken}` },
                });
                setAuthOutput(JSON.stringify({ status: res.status, data: res.data }, null, 2));
              }}
              className="px-3 py-1.5 rounded-lg border border-slate-700 text-xs disabled:opacity-50"
            >
              4. Call /oauth/userinfo
            </button>
          </div>
          <div className="text-[11px] font-mono space-y-1 text-slate-400">
            <div>PKCE Challenge: <span data-testid="oauth-pkce-challenge" className="text-slate-200">{pkceChallenge || '(none)'}</span></div>
            <div>Auth Code: <span data-testid="oauth-code-value" className="text-amber-300">{oauthCode || '(none)'}</span></div>
            <div>Access Token: <span data-testid="oauth-token-value" className="text-emerald-300">{oauthAccessToken ? `${oauthAccessToken.slice(0, 28)}...` : '(none)'}</span></div>
          </div>
        </div>
      </div>

      {/* API Key Management */}
      <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="font-semibold text-base flex items-center gap-2">
            <Key className="w-4 h-4 text-amber-400" /> API Key Management (Postgres)
          </h2>
          <div className="flex gap-2">
            <input
              aria-label="New API Key Name"
              data-testid="input-new-apikey-name"
              value={newKeyName}
              onChange={(e) => setNewKeyName(e.target.value)}
              className={`px-2.5 py-1 rounded border text-xs ${inputClass}`}
            />
            <button
              type="button"
              data-testid="btn-create-apikey"
              onClick={createApiKey}
              className="px-3 py-1 rounded bg-amber-600 text-white text-xs font-medium"
            >
              Mint API Key
            </button>
            <button
              type="button"
              data-testid="btn-list-apikeys"
              onClick={loadApiKeys}
              className="px-3 py-1 rounded border border-slate-700 text-xs"
            >
              Load Keys
            </button>
          </div>
        </div>
        {createdKeyRaw && (
          <div data-testid="newly-minted-apikey" className="p-2.5 rounded bg-emerald-950/40 border border-emerald-700 text-xs font-mono">
            Active Key: <strong>{createdKeyRaw}</strong> (auto-selected in Request Runner)
          </div>
        )}
        <div className="text-xs font-mono text-slate-400">
          Current Active X-API-Key: <span className="text-cyan-400">{apiKey}</span>
        </div>
        {apiKeys.length > 0 && (
          <div className="divide-y divide-slate-800 text-xs">
            {apiKeys.map((k) => (
              <div key={k.id} className="py-2 flex items-center justify-between">
                <div>
                  <span className="font-semibold">{k.name}</span>{' '}
                  <span className="font-mono text-slate-400">({k.key_prefix}...)</span>{' '}
                  {k.revoked && <span className="text-rose-400">[revoked]</span>}
                </div>
                {!k.revoked && (
                  <button
                    type="button"
                    onClick={() => revokeKey(k.id)}
                    className="text-rose-400 hover:text-rose-300 flex items-center gap-1"
                  >
                    <Trash2 className="w-3.5 h-3.5" /> Revoke
                  </button>
                )}
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Response & Browser Storage Inspector */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        <div className={`rounded-xl border p-4 ${cardClass}`}>
          <div className="text-xs font-semibold mb-2">Auth Probe Output</div>
          <pre data-testid="auth-probe-output" className="text-xs font-mono overflow-auto max-h-56 text-emerald-300">
            {authOutput}
          </pre>
        </div>

        <div className={`rounded-xl border p-4 space-y-3 ${cardClass}`}>
          <div className="text-xs font-semibold">Browser Storage &amp; IndexedDB Inspector</div>
          <div className="flex gap-2">
            <input
              data-testid="storage-key-input"
              value={storageKey}
              onChange={(e) => setStorageKey(e.target.value)}
              className={`px-2 py-1 rounded border text-xs w-1/3 ${inputClass}`}
              placeholder="key"
            />
            <input
              data-testid="storage-val-input"
              value={storageVal}
              onChange={(e) => setStorageVal(e.target.value)}
              className={`px-2 py-1 rounded border text-xs w-1/3 ${inputClass}`}
              placeholder="value"
            />
            <button
              type="button"
              data-testid="btn-set-localstorage"
              onClick={() => {
                localStorage.setItem(storageKey, storageVal);
                sessionStorage.setItem(storageKey, storageVal);
                document.cookie = `${storageKey}=${encodeURIComponent(storageVal)}; path=/; SameSite=Lax`;
                refreshStorageDump();
              }}
              className="px-2.5 py-1 rounded bg-indigo-600 text-white text-xs"
            >
              Set All
            </button>
            <button
              type="button"
              data-testid="btn-test-indexeddb"
              onClick={testIndexedDb}
              className="px-2.5 py-1 rounded border border-slate-700 text-xs"
            >
              IndexedDB
            </button>
          </div>
          {idbValue && (
            <div data-testid="indexeddb-output" className="text-xs font-mono text-cyan-400">
              IndexedDB readback: {idbValue}
            </div>
          )}
          <pre data-testid="storage-dump" className="text-xs font-mono overflow-auto max-h-40 text-slate-300">
            {storageDump}
          </pre>
        </div>
      </div>
    </div>
  );
};

import React, { useEffect, useState } from 'react';
import { NavLink, Outlet, useLocation } from 'react-router-dom';
import {
  Activity,
  AppWindow,
  CheckSquare,
  Compass,
  Database,
  FileText,
  Home,
  KeyRound,
  Layers,
  MessageSquareWarning,
  Moon,
  ServerCog,
  ShieldCheck,
  Shuffle,
  Sun,
  Terminal,
  X,
} from 'lucide-react';
import { useTestMode } from '../lib/testMode';
import { apiRequest } from '../lib/api';

const UI_NAV = [
  { to: '/', label: 'Dashboard', icon: Home, testId: 'nav-home' },
  { to: '/lab/navigation', label: 'Navigation & Routing', icon: Compass, testId: 'nav-navigation' },
  { to: '/lab/forms', label: 'Forms & Textboxes', icon: FileText, testId: 'nav-forms' },
  { to: '/lab/controls', label: 'Radios, Checks & Selects', icon: CheckSquare, testId: 'nav-controls' },
  { to: '/lab/dialogs', label: 'Alerts & Modals', icon: MessageSquareWarning, testId: 'nav-dialogs' },
  { to: '/lab/frames', label: 'Iframes & Windows', icon: AppWindow, testId: 'nav-frames' },
  { to: '/lab/auth', label: 'Auth, OAuth & Storage', icon: KeyRound, testId: 'nav-auth' },
  { to: '/lab/tables-files', label: 'Tables & File Upload/DL', icon: Database, testId: 'nav-tables-files' },
  { to: '/lab/interactions', label: 'Drag, ShadowDOM & Media', icon: Layers, testId: 'nav-interactions' },
];

const API_NAV = [
  { to: '/studio/api-generator', label: 'REST Generator & Runner', icon: ServerCog, testId: 'nav-api-gen' },
  { to: '/studio/graphql-queue', label: 'GraphQL & Message Queue', icon: Layers, testId: 'nav-graphql-queue' },
  { to: '/studio/soap-webhooks', label: 'SOAP / WSDL & Webhooks', icon: FileText, testId: 'nav-soap-webhooks' },
  { to: '/studio/load-chaos', label: 'Load, Chaos & Live Logs', icon: Activity, testId: 'nav-load-chaos' },
];

export const Layout: React.FC = () => {
  const {
    namespace,
    setNamespace,
    dynamicIds,
    setDynamicIds,
    theme,
    toggleTheme,
    toasts,
    dismissToast,
  } = useTestMode();

  const [apiHealth, setApiHealth] = useState<'checking' | 'healthy' | 'degraded'>('checking');
  const [nsDraft, setNsDraft] = useState(namespace);
  const location = useLocation();

  useEffect(() => {
    setNsDraft(namespace);
  }, [namespace]);

  useEffect(() => {
    let active = true;
    apiRequest<{ status: string }>('/readyz')
      .then((r) => {
        if (!active) return;
        setApiHealth(r.ok ? 'healthy' : 'degraded');
      })
      .catch(() => {
        if (active) setApiHealth('degraded');
      });
    return () => {
      active = false;
    };
  }, [location.pathname]);

  const isDark = theme === 'dark';

  return (
    <div
      className={`min-h-screen flex ${
        isDark ? 'bg-slate-950 text-slate-100' : 'bg-slate-50 text-slate-900'
      }`}
    >
      {/* Sidebar */}
      <aside
        aria-label="Primary Navigation"
        className={`w-68 shrink-0 border-r flex flex-col ${
          isDark ? 'bg-slate-900/70 border-slate-800' : 'bg-white border-slate-200'
        }`}
      >
        <div className="p-4 border-b border-inherit flex items-center gap-2.5">
          <div className="h-9 w-9 rounded-lg bg-indigo-600 text-white flex items-center justify-center shadow-sm">
            <Terminal className="w-5 h-5" />
          </div>
          <div>
            <div className="font-bold tracking-tight text-base flex items-center gap-1.5">
              TestPod
              <span className="text-[10px] uppercase px-1.5 py-0.5 rounded bg-indigo-500/20 text-indigo-400 font-semibold">
                v1.0
              </span>
            </div>
            <div className="text-xs text-slate-400">Rust + TS QA Sandbox</div>
          </div>
        </div>

        <nav className="flex-1 overflow-y-auto p-3 space-y-5">
          <div>
            <div className="px-2.5 mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-slate-400">
              UI Automation Labs
            </div>
            <div className="space-y-0.5">
              {UI_NAV.map((item) => {
                const Icon = item.icon;
                return (
                  <NavLink
                    key={item.to}
                    to={item.to}
                    end={item.to === '/'}
                    data-testid={item.testId}
                    className={({ isActive }) =>
                      `flex items-center gap-2.5 px-2.5 py-2 rounded-lg text-sm font-medium transition-colors ${
                        isActive
                          ? 'bg-indigo-600 text-white shadow-sm'
                          : isDark
                          ? 'text-slate-300 hover:bg-slate-800'
                          : 'text-slate-700 hover:bg-slate-100'
                      }`
                    }
                  >
                    <Icon className="w-4 h-4 shrink-0" />
                    <span className="truncate">{item.label}</span>
                  </NavLink>
                );
              })}
            </div>
          </div>

          <div>
            <div className="px-2.5 mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-slate-400">
              API &amp; Load Studio
            </div>
            <div className="space-y-0.5">
              {API_NAV.map((item) => {
                const Icon = item.icon;
                return (
                  <NavLink
                    key={item.to}
                    to={item.to}
                    data-testid={item.testId}
                    className={({ isActive }) =>
                      `flex items-center gap-2.5 px-2.5 py-2 rounded-lg text-sm font-medium transition-colors ${
                        isActive
                          ? 'bg-emerald-600 text-white shadow-sm'
                          : isDark
                          ? 'text-slate-300 hover:bg-slate-800'
                          : 'text-slate-700 hover:bg-slate-100'
                      }`
                    }
                  >
                    <Icon className="w-4 h-4 shrink-0" />
                    <span className="truncate">{item.label}</span>
                  </NavLink>
                );
              })}
            </div>
          </div>
        </nav>

        <div className="p-3 border-t border-inherit text-xs space-y-1.5">
          <div className="flex items-center justify-between">
            <span className="text-slate-400 flex items-center gap-1.5">
              <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" />
              Backend + Postgres
            </span>
            <span
              data-testid="backend-health-badge"
              className={`px-2 py-0.5 rounded-full text-[11px] font-medium ${
                apiHealth === 'healthy'
                  ? 'bg-emerald-500/20 text-emerald-400'
                  : apiHealth === 'checking'
                  ? 'bg-amber-500/20 text-amber-400'
                  : 'bg-rose-500/20 text-rose-400'
              }`}
            >
              {apiHealth}
            </span>
          </div>
          <div className="text-[11px] text-slate-500">
            Route: <span className="font-mono">{location.pathname}</span>
          </div>
        </div>
      </aside>

      {/* Main Content */}
      <div className="flex-1 flex flex-col min-w-0">
        <header
          className={`h-14 border-b px-5 flex items-center justify-between gap-4 shrink-0 ${
            isDark ? 'bg-slate-900/40 border-slate-800' : 'bg-white border-slate-200'
          }`}
        >
          <div className="flex items-center gap-3 text-sm">
            <span className="text-slate-400 font-medium">Namespace:</span>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                setNamespace(nsDraft);
              }}
              className="flex items-center gap-1.5"
            >
              <input
                aria-label="Test Namespace"
                data-testid="namespace-input"
                value={nsDraft}
                onChange={(e) => setNsDraft(e.target.value)}
                onBlur={() => setNamespace(nsDraft)}
                className={`px-2.5 py-1 rounded-md text-xs font-mono border w-36 ${
                  isDark
                    ? 'bg-slate-950 border-slate-700 text-slate-200'
                    : 'bg-slate-50 border-slate-300 text-slate-800'
                }`}
                placeholder="default"
              />
            </form>
          </div>

          <div className="flex items-center gap-3">
            <button
              type="button"
              data-testid="toggle-dynamic-ids"
              onClick={() => setDynamicIds(!dynamicIds)}
              title="Toggle between deterministic IDs and randomized session IDs to test resilient selectors"
              className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border transition-colors ${
                dynamicIds
                  ? 'bg-amber-500/20 border-amber-500/40 text-amber-300'
                  : isDark
                  ? 'bg-slate-800 border-slate-700 text-slate-300 hover:bg-slate-700'
                  : 'bg-slate-100 border-slate-300 text-slate-700 hover:bg-slate-200'
              }`}
            >
              <Shuffle className="w-3.5 h-3.5" />
              {dynamicIds ? 'Dynamic IDs: ON' : 'Stable IDs'}
            </button>

            <button
              type="button"
              data-testid="toggle-theme"
              aria-label="Toggle color theme"
              onClick={toggleTheme}
              className={`p-2 rounded-lg border ${
                isDark
                  ? 'bg-slate-800 border-slate-700 text-slate-200 hover:bg-slate-700'
                  : 'bg-slate-100 border-slate-300 text-slate-700 hover:bg-slate-200'
              }`}
            >
              {isDark ? <Sun className="w-4 h-4" /> : <Moon className="w-4 h-4" />}
            </button>
          </div>
        </header>

        <main className="flex-1 p-6 overflow-y-auto">
          <div className="max-w-6xl mx-auto">
            <Outlet />
          </div>
        </main>
      </div>

      {/* Global Toast Container */}
      <div
        aria-live="polite"
        data-testid="toast-container"
        className="fixed bottom-4 right-4 z-50 flex flex-col gap-2 w-80 pointer-events-none"
      >
        {toasts.map((t) => (
          <div
            key={t.id}
            data-testid={`toast-${t.kind}`}
            role="status"
            className={`pointer-events-auto rounded-lg border p-3 shadow-lg flex items-start justify-between gap-2 text-sm ${
              t.kind === 'success'
                ? 'bg-emerald-950/95 border-emerald-700 text-emerald-100'
                : t.kind === 'error'
                ? 'bg-rose-950/95 border-rose-700 text-rose-100'
                : t.kind === 'warning'
                ? 'bg-amber-950/95 border-amber-700 text-amber-100'
                : 'bg-slate-900/95 border-slate-700 text-slate-100'
            }`}
          >
            <div>
              <div className="font-semibold">{t.title}</div>
              {t.description && <div className="text-xs opacity-80 mt-0.5">{t.description}</div>}
            </div>
            <button
              type="button"
              aria-label="Dismiss notification"
              onClick={() => dismissToast(t.id)}
              className="opacity-70 hover:opacity-100"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        ))}
      </div>
    </div>
  );
};

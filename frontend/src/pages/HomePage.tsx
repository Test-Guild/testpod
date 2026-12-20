import React, { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import {
  Activity,
  AppWindow,
  ArrowRight,
  CheckSquare,
  Compass,
  Database,
  FileText,
  KeyRound,
  Layers,
  MessageSquareWarning,
  ServerCog,
  Shield,
} from 'lucide-react';
import { apiRequest } from '../lib/api';
import { useTestMode } from '../lib/testMode';

export const HomePage: React.FC = () => {
  const { namespace, theme } = useTestMode();
  const [summary, setSummary] = useState<{
    total_requests: number;
    error_requests: number;
    avg_latency_ms: number;
    p95_latency_ms: number;
  } | null>(null);

  useEffect(() => {
    apiRequest<{
      total_requests: number;
      error_requests: number;
      avg_latency_ms: number;
      p95_latency_ms: number;
    }>(`/api/v1/analytics/summary?namespace=${encodeURIComponent(namespace)}`).then((r) => {
      if (r.ok && r.data) setSummary(r.data);
    });
  }, [namespace]);

  const cardClass =
    theme === 'dark'
      ? 'bg-slate-900/60 border-slate-800 hover:border-slate-700'
      : 'bg-white border-slate-200 hover:border-slate-300';

  const labs = [
    {
      title: 'Navigation & Routing',
      desc: 'SPA links, full-page reloads, query/hash params, 302 redirects, history back/forward, 404 probes.',
      to: '/lab/navigation',
      icon: Compass,
      color: 'text-sky-400',
    },
    {
      title: 'Forms & Textboxes',
      desc: 'Text, password toggle, email, number, tel, url, search autocomplete, OTP, contenteditable, validation.',
      to: '/lab/forms',
      icon: FileText,
      color: 'text-indigo-400',
    },
    {
      title: 'Radios, Checks & Selects',
      desc: 'Tri-state checkbox trees, radio cards, ARIA switches, native & custom searchable comboboxes, cascading selects.',
      to: '/lab/controls',
      icon: CheckSquare,
      color: 'text-emerald-400',
    },
    {
      title: 'Alerts & Modal Windows',
      desc: 'Native alert/confirm/prompt, beforeunload guard, <dialog>, stacked modals, slide-over drawers, popover API.',
      to: '/lab/dialogs',
      icon: MessageSquareWarning,
      color: 'text-amber-400',
    },
    {
      title: 'Iframes & Window Handling',
      desc: 'Same-origin & 2-level nested iframes, sandboxed iframes, postMessage, window.open popups, BroadcastChannel.',
      to: '/lab/frames',
      icon: AppWindow,
      color: 'text-purple-400',
    },
    {
      title: 'Auth, OAuth2 & Storage',
      desc: 'Basic Auth challenge, Digest Auth, JWT, Cookie+CSRF, API Keys, OAuth2+PKCE, localStorage/IndexedDB.',
      to: '/lab/auth',
      icon: KeyRound,
      color: 'text-rose-400',
    },
    {
      title: 'Tables & File Upload/DL',
      desc: 'Postgres-backed sortable/filterable/paginated table, ETag edits, multipart dropzone, binary & CSV/XML downloads.',
      to: '/lab/tables-files',
      icon: Database,
      color: 'text-cyan-400',
    },
    {
      title: 'Drag, Shadow DOM & Media',
      desc: 'Kanban drag-and-drop, sliders, Open/Closed Shadow DOM, Canvas pad, clickable SVG, Audio/Video, delayed/stale elements.',
      to: '/lab/interactions',
      icon: Layers,
      color: 'text-orange-400',
    },
    {
      title: 'REST Generator & Runner',
      desc: 'Create custom Postgres-backed REST endpoints (GET..TRACE, all auths, JSON/XML/Binary/Multipart) + live client.',
      to: '/studio/api-generator',
      icon: ServerCog,
      color: 'text-emerald-400',
    },
    {
      title: 'Load, Chaos & Audit Logs',
      desc: 'Status codes, latency/flaky/large payloads, SSE, WebSockets, Postgres audit logs & k6/Playwright scripts.',
      to: '/studio/load-chaos',
      icon: Activity,
      color: 'text-pink-400',
    },
  ];

  return (
    <div className="space-y-6">
      <div className="flex flex-col md:flex-row md:items-center md:justify-between gap-4">
        <div>
          <h1 data-testid="dashboard-heading" className="text-2xl font-bold tracking-tight">
            TestPod Automated Testing Platform
          </h1>
          <p className="text-sm text-slate-400 mt-1">
            Isolated Rust (Axum + Rustls + Postgres) &amp; TypeScript (React 19) sandbox for UI, API, and Load testing.
          </p>
        </div>
        <div className="flex items-center gap-2 text-xs font-mono px-3 py-2 rounded-lg bg-indigo-500/10 border border-indigo-500/30 text-indigo-300">
          <Shield className="w-4 h-4" />
          Active Namespace: <strong data-testid="active-namespace-label">{namespace}</strong>
        </div>
      </div>

      {/* Live Stats */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
        <div className={`rounded-xl border p-4 ${cardClass}`}>
          <div className="text-xs text-slate-400">Namespace Requests</div>
          <div data-testid="stat-total-requests" className="text-2xl font-bold mt-1">
            {summary?.total_requests ?? 0}
          </div>
        </div>
        <div className={`rounded-xl border p-4 ${cardClass}`}>
          <div className="text-xs text-slate-400">4xx / 5xx Responses</div>
          <div data-testid="stat-error-requests" className="text-2xl font-bold mt-1 text-rose-400">
            {summary?.error_requests ?? 0}
          </div>
        </div>
        <div className={`rounded-xl border p-4 ${cardClass}`}>
          <div className="text-xs text-slate-400">Avg Latency</div>
          <div className="text-2xl font-bold mt-1">
            {(summary?.avg_latency_ms ?? 0).toFixed(1)} ms
          </div>
        </div>
        <div className={`rounded-xl border p-4 ${cardClass}`}>
          <div className="text-xs text-slate-400">P95 Latency</div>
          <div className="text-2xl font-bold mt-1 text-amber-400">
            {(summary?.p95_latency_ms ?? 0).toFixed(1)} ms
          </div>
        </div>
      </div>

      {/* Practice Credentials Reference */}
      <div className={`rounded-xl border p-4 ${cardClass}`}>
        <h2 className="text-sm font-semibold mb-2">Built-in Practice Credentials</h2>
        <div className="grid grid-cols-1 md:grid-cols-3 gap-3 text-xs font-mono">
          <div className="p-2.5 rounded-lg bg-slate-950/50 border border-slate-800">
            <div className="text-slate-400 mb-1">Basic / Digest / Form User</div>
            <div>user: <span className="text-emerald-400">tester</span></div>
            <div>pass: <span className="text-emerald-400">TestPod@123</span></div>
          </div>
          <div className="p-2.5 rounded-lg bg-slate-950/50 border border-slate-800">
            <div className="text-slate-400 mb-1">Demo API Key &amp; Admin</div>
            <div>X-API-Key: <span className="text-cyan-400">tpk_demo_testpod_key_2026</span></div>
            <div>admin: <span className="text-cyan-400">admin@testpod.local / Admin@TestPod123!</span></div>
          </div>
          <div className="p-2.5 rounded-lg bg-slate-950/50 border border-slate-800">
            <div className="text-slate-400 mb-1">OAuth2 Clients &amp; Load Bypass</div>
            <div>client: <span className="text-amber-400">testpod-confidential</span></div>
            <div>secret: <span className="text-amber-400">testpod-oauth-secret</span></div>
          </div>
        </div>
      </div>

      {/* Lab Cards */}
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {labs.map((lab) => {
          const Icon = lab.icon;
          return (
            <Link
              key={lab.to}
              to={lab.to}
              className={`group rounded-xl border p-4 transition-all flex flex-col justify-between ${cardClass}`}
            >
              <div>
                <div className="flex items-center justify-between">
                  <Icon className={`w-5 h-5 ${lab.color}`} />
                  <ArrowRight className="w-4 h-4 text-slate-500 group-hover:translate-x-0.5 transition-transform" />
                </div>
                <h3 className="font-semibold mt-3 text-sm">{lab.title}</h3>
                <p className="text-xs text-slate-400 mt-1 leading-relaxed">{lab.desc}</p>
              </div>
            </Link>
          );
        })}
      </div>
    </div>
  );
};

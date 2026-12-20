import React, { useState } from 'react';
import { Link, useLocation, useNavigate, useSearchParams } from 'react-router-dom';
import { ArrowLeft, ArrowRight, ExternalLink, RefreshCw } from 'lucide-react';
import { useTestMode } from '../lib/testMode';

export const NavigationLab: React.FC = () => {
  const { elId, theme, pushToast } = useTestMode();
  const [searchParams, setSearchParams] = useSearchParams();
  const location = useLocation();
  const navigate = useNavigate();

  const [paramKey, setParamKey] = useState('env');
  const [paramVal, setParamVal] = useState('staging');
  const [redirectCountdown, setRedirectCountdown] = useState<number | null>(null);

  const cardClass =
    theme === 'dark' ? 'bg-slate-900/60 border-slate-800' : 'bg-white border-slate-200';
  const inputClass =
    theme === 'dark'
      ? 'bg-slate-950 border-slate-700 text-slate-100'
      : 'bg-white border-slate-300 text-slate-900';

  const triggerDelayedRedirect = () => {
    setRedirectCountdown(2);
    const timer = setInterval(() => {
      setRedirectCountdown((prev) => {
        if (prev === null || prev <= 1) {
          clearInterval(timer);
          navigate('/lab/navigation?delayed_redirect=done#section-hash-target');
          pushToast('Delayed redirect completed', 'success');
          return null;
        }
        return prev - 1;
      });
    }, 1000);
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-bold">Navigation &amp; Routing Lab</h1>
        <p className="text-sm text-slate-400 mt-1">
          Test SPA transitions, full document reloads, query parameters, hash anchors, history back/forward, and HTTP 302 / 404 routes.
        </p>
      </div>

      {/* Live Location Readout */}
      <div className={`rounded-xl border p-4 ${cardClass}`}>
        <h2 className="text-sm font-semibold mb-2">Current Browser Location State</h2>
        <div className="grid grid-cols-1 md:grid-cols-3 gap-3 text-xs font-mono">
          <div>
            <span className="text-slate-400">Pathname:</span>{' '}
            <span data-testid="nav-current-pathname" className="text-indigo-400">
              {location.pathname}
            </span>
          </div>
          <div>
            <span className="text-slate-400">Search:</span>{' '}
            <span data-testid="nav-current-search" className="text-emerald-400">
              {location.search || '(empty)'}
            </span>
          </div>
          <div>
            <span className="text-slate-400">Hash:</span>{' '}
            <span data-testid="nav-current-hash" className="text-amber-400">
              {location.hash || '(empty)'}
            </span>
          </div>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
        {/* Links & Reloads */}
        <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
          <h2 className="font-semibold text-base">Link Types &amp; Redirects</h2>
          <div className="flex flex-wrap gap-2">
            <Link
              id={elId('spa-link-forms')}
              data-testid="spa-link-forms"
              to="/lab/forms"
              className="px-3 py-1.5 rounded-lg bg-indigo-600 text-white text-xs font-medium hover:bg-indigo-500"
            >
              SPA Link → Forms Lab
            </Link>
            <a
              id={elId('hard-reload-link')}
              data-testid="hard-reload-link"
              href="/lab/navigation?reloaded=true"
              className="px-3 py-1.5 rounded-lg bg-slate-700 text-white text-xs font-medium hover:bg-slate-600 flex items-center gap-1"
            >
              <RefreshCw className="w-3.5 h-3.5" /> Full Document Reload Link
            </a>
            <a
              id={elId('http-302-link')}
              data-testid="http-302-link"
              href="/api/v1/status/302"
              className="px-3 py-1.5 rounded-lg bg-amber-600 text-white text-xs font-medium hover:bg-amber-500"
            >
              Server HTTP 302 Redirect
            </a>
            <Link
              id={elId('broken-404-link')}
              data-testid="broken-404-link"
              to="/this-route-does-not-exist-404"
              className="px-3 py-1.5 rounded-lg bg-rose-600 text-white text-xs font-medium hover:bg-rose-500"
            >
              Broken Link (404 Page)
            </Link>
            <a
              id={elId('external-target-link')}
              data-testid="external-target-link"
              href="/lab/frames/popup"
              target="_blank"
              rel="noopener noreferrer"
              className="px-3 py-1.5 rounded-lg border border-slate-600 text-xs font-medium flex items-center gap-1"
            >
              New Tab Link <ExternalLink className="w-3.5 h-3.5" />
            </a>
          </div>

          <div className="pt-2 border-t border-slate-800 flex items-center gap-3">
            <button
              type="button"
              id={elId('btn-delayed-redirect')}
              data-testid="btn-delayed-redirect"
              onClick={triggerDelayedRedirect}
              disabled={redirectCountdown !== null}
              className="px-3 py-1.5 rounded-lg bg-emerald-600 text-white text-xs font-medium hover:bg-emerald-500 disabled:opacity-50"
            >
              {redirectCountdown !== null
                ? `Redirecting in ${redirectCountdown}s...`
                : 'Trigger 2s Delayed Redirect'}
            </button>

            <button
              type="button"
              data-testid="btn-history-back"
              onClick={() => navigate(-1)}
              className="px-2.5 py-1.5 rounded-lg border border-slate-700 text-xs flex items-center gap-1"
            >
              <ArrowLeft className="w-3.5 h-3.5" /> Back
            </button>
            <button
              type="button"
              data-testid="btn-history-forward"
              onClick={() => navigate(1)}
              className="px-2.5 py-1.5 rounded-lg border border-slate-700 text-xs flex items-center gap-1"
            >
              Forward <ArrowRight className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        {/* Query Parameter Manipulator */}
        <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
          <h2 className="font-semibold text-base">Query Parameters &amp; Hash Anchors</h2>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              const next = new URLSearchParams(searchParams);
              if (paramKey.trim()) next.set(paramKey.trim(), paramVal);
              setSearchParams(next);
            }}
            className="flex gap-2"
          >
            <input
              aria-label="Query Key"
              data-testid="query-key-input"
              value={paramKey}
              onChange={(e) => setParamKey(e.target.value)}
              className={`px-2.5 py-1.5 rounded-lg border text-xs w-1/3 ${inputClass}`}
              placeholder="key"
            />
            <input
              aria-label="Query Value"
              data-testid="query-val-input"
              value={paramVal}
              onChange={(e) => setParamVal(e.target.value)}
              className={`px-2.5 py-1.5 rounded-lg border text-xs w-1/3 ${inputClass}`}
              placeholder="value"
            />
            <button
              type="submit"
              data-testid="btn-apply-query"
              className="px-3 py-1.5 rounded-lg bg-indigo-600 text-white text-xs font-medium"
            >
              Set Param
            </button>
          </form>

          <div className="flex flex-wrap gap-2 pt-2">
            <a
              data-testid="hash-jump-link"
              href="#section-hash-target"
              className="px-3 py-1.5 rounded-lg border border-slate-700 text-xs"
            >
              Jump to #section-hash-target
            </a>
            <button
              type="button"
              data-testid="btn-clear-query"
              onClick={() => setSearchParams({})}
              className="px-3 py-1.5 rounded-lg border border-slate-700 text-xs"
            >
              Clear Query Params
            </button>
          </div>
        </div>
      </div>

      {/* Hash target section */}
      <div
        id="section-hash-target"
        data-testid="hash-target-section"
        className={`rounded-xl border p-6 ${cardClass}`}
      >
        <h2 className="font-semibold text-base">Hash Anchor Target (#section-hash-target)</h2>
        <p className="text-xs text-slate-400 mt-1">
          Verify scroll-into-view and URL hash fragment assertions here.
        </p>
      </div>
    </div>
  );
};

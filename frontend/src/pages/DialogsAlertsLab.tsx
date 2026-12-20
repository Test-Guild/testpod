import React, { useEffect, useRef, useState } from 'react';
import { X } from 'lucide-react';
import { useTestMode } from '../lib/testMode';

export const DialogsAlertsLab: React.FC = () => {
  const { theme, pushToast } = useTestMode();
  const [dialogResult, setDialogResult] = useState<string>('No native dialog triggered yet');
  const [guardUnsaved, setGuardUnsaved] = useState(false);

  const nativeDialogRef = useRef<HTMLDialogElement | null>(null);
  const [ariaModalOpen, setAriaModalOpen] = useState(false);
  const [nestedModalOpen, setNestedModalOpen] = useState(false);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [modalNote, setModalNote] = useState('');

  useEffect(() => {
    const handler = (e: BeforeUnloadEvent) => {
      if (!guardUnsaved) return;
      e.preventDefault();
      e.returnValue = '';
    };
    window.addEventListener('beforeunload', handler);
    return () => window.removeEventListener('beforeunload', handler);
  }, [guardUnsaved]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        if (nestedModalOpen) setNestedModalOpen(false);
        else if (ariaModalOpen) setAriaModalOpen(false);
        else if (drawerOpen) setDrawerOpen(false);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [ariaModalOpen, nestedModalOpen, drawerOpen]);

  const cardClass =
    theme === 'dark' ? 'bg-slate-900/60 border-slate-800' : 'bg-white border-slate-200';

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-bold">Alerts, Native Dialogs &amp; Modal Windows Lab</h1>
        <p className="text-sm text-slate-400 mt-1">
          Practice native browser alert/confirm/prompt dialogs, beforeunload guards, HTML5 &lt;dialog&gt;, stacked ARIA modals, slide-over drawers, and popovers.
        </p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
        {/* Native Browser Dialogs */}
        <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
          <h2 className="font-semibold text-base">Native Browser Dialogs</h2>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              data-testid="btn-native-alert"
              onClick={() => {
                window.alert('TestPod Native Alert Triggered!');
                setDialogResult('Alert dismissed at ' + new Date().toLocaleTimeString());
              }}
              className="px-3 py-1.5 rounded-lg bg-indigo-600 text-white text-xs font-medium"
            >
              Trigger window.alert()
            </button>
            <button
              type="button"
              data-testid="btn-native-confirm"
              onClick={() => {
                const ok = window.confirm('Do you confirm deleting this test record?');
                setDialogResult(`Confirm result: ${ok ? 'ACCEPTED (true)' : 'DISMISSED (false)'}`);
              }}
              className="px-3 py-1.5 rounded-lg bg-amber-600 text-white text-xs font-medium"
            >
              Trigger window.confirm()
            </button>
            <button
              type="button"
              data-testid="btn-native-prompt"
              onClick={() => {
                const ans = window.prompt('Enter environment tag:', 'qa-sandbox');
                setDialogResult(`Prompt result: ${ans === null ? '(cancelled)' : ans}`);
              }}
              className="px-3 py-1.5 rounded-lg bg-emerald-600 text-white text-xs font-medium"
            >
              Trigger window.prompt()
            </button>
          </div>

          <div
            data-testid="native-dialog-result"
            className="p-3 rounded-lg bg-slate-950/60 border border-slate-800 text-xs font-mono"
          >
            {dialogResult}
          </div>

          <label className="flex items-center gap-2 text-xs pt-2 border-t border-slate-800 cursor-pointer">
            <input
              type="checkbox"
              data-testid="checkbox-beforeunload"
              checked={guardUnsaved}
              onChange={(e) => setGuardUnsaved(e.target.checked)}
            />
            Enable `beforeunload` unsaved changes warning on navigation/close
          </label>
        </div>

        {/* Modals, Drawers, Popovers & Toasts */}
        <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
          <h2 className="font-semibold text-base">HTML5 &lt;dialog&gt;, Stacked Modals &amp; Drawers</h2>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              data-testid="btn-open-html5-dialog"
              onClick={() => nativeDialogRef.current?.showModal()}
              className="px-3 py-1.5 rounded-lg bg-indigo-600 text-white text-xs font-medium"
            >
              Open &lt;dialog&gt; Modal
            </button>
            <button
              type="button"
              data-testid="btn-open-aria-modal"
              onClick={() => setAriaModalOpen(true)}
              className="px-3 py-1.5 rounded-lg bg-purple-600 text-white text-xs font-medium"
            >
              Open Stacked ARIA Modal
            </button>
            <button
              type="button"
              data-testid="btn-open-drawer"
              onClick={() => setDrawerOpen(true)}
              className="px-3 py-1.5 rounded-lg bg-cyan-600 text-white text-xs font-medium"
            >
              Open Slide-Over Drawer
            </button>
            <button
              type="button"
              popoverTarget="testpod-native-popover"
              data-testid="btn-toggle-popover"
              className="px-3 py-1.5 rounded-lg border border-slate-600 text-xs font-medium"
            >
              Toggle HTML Popover
            </button>
          </div>

          <div
            id="testpod-native-popover"
            popover="auto"
            data-testid="native-popover-panel"
            className="rounded-xl border border-slate-700 bg-slate-900 text-slate-100 p-4 shadow-2xl max-w-xs text-xs"
          >
            <div className="font-semibold mb-1">Native HTML Popover API</div>
            <p className="text-slate-400">
              Dismiss automatically by clicking outside or pressing Escape.
            </p>
          </div>

          <div className="pt-2 border-t border-slate-800 flex flex-wrap gap-2">
            <button
              type="button"
              data-testid="btn-toast-success"
              onClick={() => pushToast('Deployment Passed', 'success', 'All 42 smoke checks green.')}
              className="px-2.5 py-1 rounded bg-emerald-700 text-white text-xs"
            >
              Success Toast
            </button>
            <button
              type="button"
              data-testid="btn-toast-error"
              onClick={() => pushToast('Gateway Timeout', 'error', 'Upstream returned HTTP 504.')}
              className="px-2.5 py-1 rounded bg-rose-700 text-white text-xs"
            >
              Error Toast
            </button>
          </div>
        </div>
      </div>

      {/* HTML5 <dialog> */}
      <dialog
        ref={nativeDialogRef}
        data-testid="html5-dialog"
        className="m-auto rounded-xl border border-slate-700 bg-slate-900 text-slate-100 p-6 shadow-2xl backdrop:bg-black/70 max-w-md w-full"
      >
        <div className="flex items-center justify-between mb-3">
          <h3 className="font-semibold">Native &lt;dialog&gt; Window</h3>
          <button
            type="button"
            data-testid="btn-close-html5-dialog"
            onClick={() => nativeDialogRef.current?.close()}
            className="text-slate-400 hover:text-white"
          >
            <X className="w-4 h-4" />
          </button>
        </div>
        <p className="text-xs text-slate-400 mb-4">
          Rendered in the browser top-layer via `showModal()`.
        </p>
        <input
          data-testid="html5-dialog-input"
          value={modalNote}
          onChange={(e) => setModalNote(e.target.value)}
          placeholder="Type inside <dialog>..."
          className="w-full px-3 py-1.5 rounded-lg border border-slate-700 bg-slate-950 text-xs mb-4"
        />
        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={() => nativeDialogRef.current?.close()}
            className="px-3 py-1.5 rounded-lg border border-slate-700 text-xs"
          >
            Cancel
          </button>
          <button
            type="button"
            data-testid="btn-save-html5-dialog"
            onClick={() => {
              setDialogResult(`Saved <dialog> note: ${modalNote || '(empty)'}`);
              nativeDialogRef.current?.close();
            }}
            className="px-3 py-1.5 rounded-lg bg-indigo-600 text-white text-xs"
          >
            Save &amp; Close
          </button>
        </div>
      </dialog>

      {/* Stacked ARIA Modal */}
      {ariaModalOpen && (
        <div
          className="fixed inset-0 z-40 bg-black/70 flex items-center justify-center p-4"
          onClick={() => setAriaModalOpen(false)}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="aria-modal-title"
            data-testid="aria-modal-level-1"
            onClick={(e) => e.stopPropagation()}
            className="rounded-xl border border-slate-700 bg-slate-900 p-6 max-w-md w-full space-y-4 shadow-2xl"
          >
            <div className="flex items-center justify-between">
              <h3 id="aria-modal-title" className="font-semibold">
                ARIA Modal (Level 1)
              </h3>
              <button
                type="button"
                aria-label="Close modal"
                data-testid="btn-close-aria-modal"
                onClick={() => setAriaModalOpen(false)}
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <p className="text-xs text-slate-400">
              Supports backdrop click, Escape key, and launching a stacked Level 2 confirmation modal.
            </p>
            <div className="flex justify-end gap-2">
              <button
                type="button"
                data-testid="btn-open-nested-modal"
                onClick={() => setNestedModalOpen(true)}
                className="px-3 py-1.5 rounded-lg bg-amber-600 text-white text-xs"
              >
                Open Nested Modal (Level 2)
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Nested Modal Level 2 */}
      {nestedModalOpen && (
        <div
          className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4"
          onClick={() => setNestedModalOpen(false)}
        >
          <div
            role="dialog"
            aria-modal="true"
            data-testid="aria-modal-level-2"
            onClick={(e) => e.stopPropagation()}
            className="rounded-xl border border-amber-600/60 bg-slate-950 p-5 max-w-sm w-full space-y-3 shadow-2xl"
          >
            <h4 className="font-semibold text-sm text-amber-300">Nested Modal (Level 2)</h4>
            <p className="text-xs text-slate-400">Confirm nested action to close both modals.</p>
            <div className="flex justify-end gap-2">
              <button
                type="button"
                data-testid="btn-close-nested-only"
                onClick={() => setNestedModalOpen(false)}
                className="px-3 py-1 rounded border border-slate-700 text-xs"
              >
                Back
              </button>
              <button
                type="button"
                data-testid="btn-confirm-nested-all"
                onClick={() => {
                  setNestedModalOpen(false);
                  setAriaModalOpen(false);
                  setDialogResult('Confirmed nested Level 2 modal');
                }}
                className="px-3 py-1 rounded bg-emerald-600 text-white text-xs"
              >
                Confirm All
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Slide-over Drawer */}
      {drawerOpen && (
        <div className="fixed inset-0 z-40 bg-black/60 flex justify-end" onClick={() => setDrawerOpen(false)}>
          <div
            role="dialog"
            aria-modal="true"
            data-testid="slide-over-drawer"
            onClick={(e) => e.stopPropagation()}
            className="w-80 bg-slate-900 border-l border-slate-800 h-full p-5 flex flex-col justify-between"
          >
            <div>
              <div className="flex items-center justify-between mb-4">
                <h3 className="font-semibold">Inspector Drawer</h3>
                <button
                  type="button"
                  data-testid="btn-close-drawer"
                  onClick={() => setDrawerOpen(false)}
                >
                  <X className="w-4 h-4" />
                </button>
              </div>
              <p className="text-xs text-slate-400">
                Slide-over panel for testing off-canvas drawers and focus management.
              </p>
            </div>
            <button
              type="button"
              onClick={() => setDrawerOpen(false)}
              className="w-full py-2 rounded-lg bg-indigo-600 text-white text-xs font-medium"
            >
              Done
            </button>
          </div>
        </div>
      )}
    </div>
  );
};

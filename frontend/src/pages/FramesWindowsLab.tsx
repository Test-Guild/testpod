import React, { useEffect, useRef, useState } from 'react';
import { ExternalLink, Send } from 'lucide-react';
import { useTestMode } from '../lib/testMode';

export const FramesWindowsLab: React.FC = () => {
  const { theme } = useTestMode();
  const iframeRef = useRef<HTMLIFrameElement | null>(null);
  const [messages, setMessages] = useState<string[]>([]);
  const [msgToFrame, setMsgToFrame] = useState('Hello from Parent Window');
  const [broadcastInput, setBroadcastInput] = useState('Sync ping across tabs');
  const [popupLog, setPopupLog] = useState<string>('No popup messages yet');

  useEffect(() => {
    const onMsg = (ev: MessageEvent) => {
      if (ev.origin !== window.location.origin) return;
      if (typeof ev.data === 'object' && ev.data?.source === 'testpod-frame') {
        setMessages((prev) => [`[from iframe] ${ev.data.text}`, ...prev.slice(0, 9)]);
      } else if (typeof ev.data === 'object' && ev.data?.source === 'testpod-popup') {
        setPopupLog(`[from popup] ${ev.data.text}`);
      }
    };
    window.addEventListener('message', onMsg);

    const bc = new BroadcastChannel('testpod_sync');
    bc.onmessage = (ev) => {
      setMessages((prev) => [`[BroadcastChannel] ${ev.data}`, ...prev.slice(0, 9)]);
    };

    return () => {
      window.removeEventListener('message', onMsg);
      bc.close();
    };
  }, []);

  const sendToIframe = () => {
    iframeRef.current?.contentWindow?.postMessage(
      { source: 'testpod-parent', text: msgToFrame },
      window.location.origin
    );
  };

  const openPopupWindow = () => {
    window.open(
      '/lab/frames/popup',
      'testpod_popup',
      'width=520,height=480,noopener=false'
    );
  };

  const sendBroadcast = () => {
    const bc = new BroadcastChannel('testpod_sync');
    bc.postMessage(broadcastInput);
    setMessages((prev) => [`[BroadcastChannel sent] ${broadcastInput}`, ...prev.slice(0, 9)]);
    bc.close();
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
        <h1 className="text-2xl font-bold">Iframes &amp; Window Handling Lab</h1>
        <p className="text-sm text-slate-400 mt-1">
          Test same-origin &amp; 2-level nested iframes, sandboxed iframes, postMessage bridges, new tabs (`target="_blank"`), `window.open()` popups, and `BroadcastChannel`.
        </p>
      </div>

      {/* Window / Tab Handling */}
      <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
        <h2 className="font-semibold text-base">Windows, Tabs &amp; BroadcastChannel</h2>
        <div className="flex flex-wrap gap-3">
          <button
            type="button"
            data-testid="btn-open-popup"
            onClick={openPopupWindow}
            className="px-3.5 py-2 rounded-lg bg-indigo-600 text-white text-xs font-medium flex items-center gap-1.5"
          >
            <ExternalLink className="w-3.5 h-3.5" /> Open Popup Window (`window.open`)
          </button>
          <a
            data-testid="link-new-tab"
            href="/lab/frames/popup"
            target="_blank"
            rel="opener"
            className="px-3.5 py-2 rounded-lg bg-emerald-600 text-white text-xs font-medium flex items-center gap-1.5"
          >
            <ExternalLink className="w-3.5 h-3.5" /> Open in New Tab (`target="_blank"`)
          </a>
        </div>

        <div
          data-testid="popup-message-log"
          className="p-2.5 rounded-lg bg-slate-950/60 border border-slate-800 text-xs font-mono"
        >
          {popupLog}
        </div>

        <div className="flex gap-2">
          <input
            aria-label="BroadcastChannel message"
            data-testid="input-broadcast-msg"
            value={broadcastInput}
            onChange={(e) => setBroadcastInput(e.target.value)}
            className={`flex-1 px-3 py-1.5 rounded-lg border text-xs ${inputClass}`}
          />
          <button
            type="button"
            data-testid="btn-send-broadcast"
            onClick={sendBroadcast}
            className="px-3 py-1.5 rounded-lg border border-slate-600 text-xs font-medium"
          >
            Broadcast to Other Tabs
          </button>
        </div>
      </div>

      {/* Same-Origin Nested Iframe + postMessage */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
          <h2 className="font-semibold text-base">Same-Origin Iframe (with Nested Level-2 Frame)</h2>
          <div className="flex gap-2">
            <input
              aria-label="Message to iframe"
              data-testid="input-parent-to-iframe"
              value={msgToFrame}
              onChange={(e) => setMsgToFrame(e.target.value)}
              className={`flex-1 px-3 py-1.5 rounded-lg border text-xs ${inputClass}`}
            />
            <button
              type="button"
              data-testid="btn-send-to-iframe"
              onClick={sendToIframe}
              className="px-3 py-1.5 rounded-lg bg-indigo-600 text-white text-xs flex items-center gap-1"
            >
              <Send className="w-3.5 h-3.5" /> postMessage
            </button>
          </div>

          <iframe
            ref={iframeRef}
            title="TestPod Level 1 Frame"
            data-testid="iframe-level-1"
            src="/lab/frames/inner"
            className="w-full h-80 rounded-lg border border-slate-700 bg-slate-950"
          />

          <div
            data-testid="iframe-message-log"
            className="p-2.5 rounded-lg bg-slate-950/60 border border-slate-800 text-xs font-mono max-h-28 overflow-y-auto"
          >
            {messages.length === 0 ? 'Waiting for postMessage events...' : messages.map((m, i) => <div key={i}>{m}</div>)}
          </div>
        </div>

        {/* Sandboxed Iframe */}
        <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
          <h2 className="font-semibold text-base">Sandboxed Iframe (`sandbox="allow-scripts allow-forms"`)</h2>
          <p className="text-xs text-slate-400">
            Isolated origin sandbox without `allow-same-origin` for testing cross-context frame locators.
          </p>
          <iframe
            title="Sandboxed Frame"
            data-testid="iframe-sandboxed"
            sandbox="allow-scripts allow-forms"
            className="w-full h-80 rounded-lg border border-slate-700 bg-white"
            srcDoc={`<!doctype html>
<html>
  <body style="font-family:sans-serif;padding:16px;background:#0f172a;color:#e2e8f0;">
    <h3 style="margin-top:0;">Sandboxed Frame Content</h3>
    <form onsubmit="event.preventDefault();document.getElementById('out').textContent='Submitted: '+document.getElementById('sb-input').value;">
      <input id="sb-input" data-testid="sandbox-input" placeholder="Type inside sandbox..." style="padding:6px;border-radius:6px;border:1px solid #334155;background:#020617;color:#fff;" />
      <button type="submit" data-testid="sandbox-submit" style="padding:6px 12px;border-radius:6px;background:#4f46e5;color:#fff;border:none;cursor:pointer;">Submit</button>
    </form>
    <p id="out" data-testid="sandbox-output" style="margin-top:12px;font-family:monospace;color:#34d399;"></p>
  </body>
</html>`}
          />
        </div>
      </div>
    </div>
  );
};

export const InnerIframePage: React.FC = () => {
  const [text, setText] = useState('');
  const [received, setReceived] = useState('None yet');

  useEffect(() => {
    const h = (e: MessageEvent) => {
      if (e.data?.source === 'testpod-parent') {
        setReceived(e.data.text);
      }
    };
    window.addEventListener('message', h);
    return () => window.removeEventListener('message', h);
  }, []);

  return (
    <div className="p-4 bg-slate-950 text-slate-100 min-h-screen space-y-3 text-xs">
      <div className="font-semibold text-sm text-indigo-300">Level 1 Iframe (/lab/frames/inner)</div>
      <div>
        Received from parent: <strong data-testid="iframe-received-msg">{received}</strong>
      </div>
      <div className="flex gap-2">
        <input
          data-testid="iframe-level1-input"
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder="Reply to parent..."
          className="px-2.5 py-1 rounded border border-slate-700 bg-slate-900 text-xs flex-1"
        />
        <button
          type="button"
          data-testid="iframe-level1-send"
          onClick={() =>
            window.parent.postMessage(
              { source: 'testpod-frame', text: text || 'Ping from Level 1' },
              window.location.origin
            )
          }
          className="px-3 py-1 rounded bg-emerald-600 text-white"
        >
          Send to Parent
        </button>
      </div>

      <iframe
        title="TestPod Level 2 Nested Frame"
        data-testid="iframe-level-2"
        src="/lab/frames/nested"
        className="w-full h-36 rounded border border-slate-800"
      />
    </div>
  );
};

export const NestedLevel2IframePage: React.FC = () => {
  const [clicked, setClicked] = useState(0);
  return (
    <div className="p-3 bg-slate-900 text-slate-100 min-h-screen space-y-2 text-xs">
      <div className="font-semibold text-amber-300">Level 2 Nested Iframe</div>
      <button
        type="button"
        data-testid="nested-iframe-btn"
        onClick={() => setClicked((c) => c + 1)}
        className="px-3 py-1 rounded bg-amber-600 text-white"
      >
        Nested Clicks: <span data-testid="nested-iframe-count">{clicked}</span>
      </button>
    </div>
  );
};

export const PopupWindowPage: React.FC = () => {
  const [msg, setMsg] = useState('Approved from popup window');
  const [bcLog, setBcLog] = useState('');

  useEffect(() => {
    const bc = new BroadcastChannel('testpod_sync');
    bc.onmessage = (ev) => setBcLog(String(ev.data));
    return () => bc.close();
  }, []);

  return (
    <div className="p-6 bg-slate-950 text-slate-100 min-h-screen space-y-4">
      <h1 className="text-lg font-bold">TestPod Popup / New Tab Window</h1>
      <p className="text-xs text-slate-400">
        Has `window.opener`: <strong data-testid="popup-has-opener">{String(Boolean(window.opener))}</strong>
      </p>
      <div className="flex gap-2">
        <input
          data-testid="popup-msg-input"
          value={msg}
          onChange={(e) => setMsg(e.target.value)}
          className="flex-1 px-3 py-1.5 rounded-lg border border-slate-700 bg-slate-900 text-xs"
        />
        <button
          type="button"
          data-testid="btn-popup-send-opener"
          onClick={() => {
            window.opener?.postMessage(
              { source: 'testpod-popup', text: msg },
              window.location.origin
            );
          }}
          className="px-3 py-1.5 rounded-lg bg-indigo-600 text-white text-xs"
        >
          Send to Opener
        </button>
      </div>
      {bcLog && (
        <div className="text-xs font-mono text-emerald-400">Broadcast received: {bcLog}</div>
      )}
      <button
        type="button"
        data-testid="btn-close-popup"
        onClick={() => window.close()}
        className="px-3 py-1.5 rounded-lg border border-slate-700 text-xs"
      >
        Close Window
      </button>
    </div>
  );
};

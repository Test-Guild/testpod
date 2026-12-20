import React, { useEffect, useMemo, useRef, useState } from 'react';
import { Copy, Keyboard, MapPin, Wifi } from 'lucide-react';
import { ShadowDomLab } from '../components/ShadowDomLab';
import { useTestMode } from '../lib/testMode';

interface TaskCard {
  id: string;
  title: string;
  col: 'todo' | 'doing' | 'done';
}

function createSilentWavDataUri(): string {
  // Minimal valid 0.5-sec PCM WAV (8kHz mono 8-bit) with subtle tone
  const sampleRate = 8000;
  const numSamples = 4000;
  const buffer = new ArrayBuffer(44 + numSamples);
  const view = new DataView(buffer);
  const writeStr = (off: number, s: string) => {
    for (let i = 0; i < s.length; i++) view.setUint8(off + i, s.charCodeAt(i));
  };
  writeStr(0, 'RIFF');
  view.setUint32(4, 36 + numSamples, true);
  writeStr(8, 'WAVE');
  writeStr(12, 'fmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, sampleRate, true);
  view.setUint16(32, 1, true);
  view.setUint16(34, 8, true);
  writeStr(36, 'data');
  view.setUint32(40, numSamples, true);
  for (let i = 0; i < numSamples; i++) {
    view.setUint8(44 + i, 128 + Math.round(25 * Math.sin((2 * Math.PI * 440 * i) / sampleRate)));
  }
  const bytes = new Uint8Array(buffer);
  let bin = '';
  bytes.forEach((b) => {
    bin += String.fromCharCode(b);
  });
  return `data:audio/wav;base64,${btoa(bin)}`;
}

export const InteractionsMediaLab: React.FC = () => {
  const { theme, pushToast } = useTestMode();

  // Kanban Drag & Drop
  const [tasks, setTasks] = useState<TaskCard[]>([
    { id: 'task-1', title: 'Write Playwright Smoke', col: 'todo' },
    { id: 'task-2', title: 'Run k6 Load Benchmark', col: 'doing' },
    { id: 'task-3', title: 'Verify TLS 1.3 Certs', col: 'done' },
  ]);
  const [draggedId, setDraggedId] = useState<string | null>(null);

  // Sliders, Dates & Color
  const [sliderVal, setSliderVal] = useState(65);
  const [colorVal, setColorVal] = useState('#6366f1');
  const [dateVal, setDateVal] = useState('2026-12-20');
  const [timeVal, setTimeVal] = useState('14:30');

  // Mouse Gestures
  const [dblCount, setDblCount] = useState(0);
  const [ctxMenu, setCtxMenu] = useState<{ x: number; y: number } | null>(null);
  const [ctxAction, setCtxAction] = useState('Right-click the box below');

  // Delayed & Stale Element simulation
  const [delayedVisible, setDelayedVisible] = useState(false);
  const [staleGen, setStaleGen] = useState(1);

  // Canvas
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const drawingRef = useRef(false);
  const [canvasPoints, setCanvasPoints] = useState(0);

  // SVG
  const [selectedBar, setSelectedBar] = useState<string>('None');

  // Media
  const audioSrc = useMemo(() => createSilentWavDataUri(), []);
  const [mediaLog, setMediaLog] = useState<string[]>([]);

  // Clipboard, Geolocation, Keyboard, Online
  const [clipText, setClipText] = useState('testpod-clip-token-99');
  const [geoText, setGeoText] = useState('Not requested');
  const [lastKey, setLastKey] = useState('Press any key while focused');
  const [online, setOnline] = useState(navigator.onLine);

  useEffect(() => {
    const onOnline = () => setOnline(true);
    const onOffline = () => setOnline(false);
    window.addEventListener('online', onOnline);
    window.addEventListener('offline', onOffline);
    return () => {
      window.removeEventListener('online', onOnline);
      window.removeEventListener('offline', onOffline);
    };
  }, []);

  const cardClass =
    theme === 'dark' ? 'bg-slate-900/60 border-slate-800' : 'bg-white border-slate-200';
  const inputClass =
    theme === 'dark'
      ? 'bg-slate-950 border-slate-700 text-slate-100'
      : 'bg-white border-slate-300 text-slate-900';

  const drawCanvasPoint = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!drawingRef.current || !canvasRef.current) return;
    const rect = canvasRef.current.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    const ctx = canvasRef.current.getContext('2d');
    if (ctx) {
      ctx.fillStyle = colorVal;
      ctx.beginPath();
      ctx.arc(x, y, 3, 0, Math.PI * 2);
      ctx.fill();
      setCanvasPoints((p) => p + 1);
    }
  };

  return (
    <div className="space-y-6" onClick={() => setCtxMenu(null)}>
      <div>
        <h1 className="text-2xl font-bold">
          Drag &amp; Drop, Shadow DOM, Canvas, Media &amp; Browser APIs
        </h1>
        <p className="text-sm text-slate-400 mt-1">
          Kanban drag-and-drop, sliders/dates/color, hover/dblclick/contextmenu, delayed &amp; stale elements, Open/Closed Shadow DOM, Canvas, SVG, Audio, Clipboard &amp; Geolocation.
        </p>
      </div>

      {/* Kanban Drag & Drop */}
      <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
        <h2 className="font-semibold text-base">HTML5 Drag &amp; Drop Kanban</h2>
        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          {(['todo', 'doing', 'done'] as const).map((col) => (
            <div
              key={col}
              data-testid={`kanban-col-${col}`}
              onDragOver={(e) => e.preventDefault()}
              onDrop={() => {
                if (!draggedId) return;
                setTasks((prev) =>
                  prev.map((t) => (t.id === draggedId ? { ...t, col } : t))
                );
                setDraggedId(null);
              }}
              className="rounded-lg border border-slate-700 bg-slate-950/50 p-3 min-h-32 space-y-2"
            >
              <div className="text-xs font-semibold uppercase tracking-wider text-slate-400">
                {col}
              </div>
              {tasks
                .filter((t) => t.col === col)
                .map((t) => (
                  <div
                    key={t.id}
                    draggable
                    data-testid={`kanban-card-${t.id}`}
                    onDragStart={() => setDraggedId(t.id)}
                    className="p-2.5 rounded-lg bg-slate-800 border border-slate-700 text-xs font-medium cursor-grab active:cursor-grabbing"
                  >
                    {t.title}
                  </div>
                ))}
            </div>
          ))}
        </div>
      </div>

      {/* Sliders, Pickers, Mouse Gestures & Explicit Wait */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
        <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
          <h2 className="font-semibold text-base">Sliders, Date, Time &amp; Color Pickers</h2>
          <div>
            <label htmlFor="range-slider" className="block text-xs mb-1">
              Threshold Slider: <strong data-testid="slider-value">{sliderVal}%</strong>
            </label>
            <input
              id="range-slider"
              data-testid="range-slider"
              type="range"
              min={0}
              max={100}
              value={sliderVal}
              onChange={(e) => setSliderVal(Number(e.target.value))}
              className="w-full"
            />
          </div>

          <div className="grid grid-cols-3 gap-2">
            <div>
              <label htmlFor="picker-date" className="block text-xs mb-1">Date</label>
              <input
                id="picker-date"
                data-testid="picker-date"
                type="date"
                value={dateVal}
                onChange={(e) => setDateVal(e.target.value)}
                className={`w-full px-2 py-1 rounded border text-xs ${inputClass}`}
              />
            </div>
            <div>
              <label htmlFor="picker-time" className="block text-xs mb-1">Time</label>
              <input
                id="picker-time"
                data-testid="picker-time"
                type="time"
                value={timeVal}
                onChange={(e) => setTimeVal(e.target.value)}
                className={`w-full px-2 py-1 rounded border text-xs ${inputClass}`}
              />
            </div>
            <div>
              <label htmlFor="picker-color" className="block text-xs mb-1">Color ({colorVal})</label>
              <input
                id="picker-color"
                data-testid="picker-color"
                type="color"
                value={colorVal}
                onChange={(e) => setColorVal(e.target.value)}
                className="w-full h-8 rounded border border-slate-700 bg-transparent"
              />
            </div>
          </div>

          {/* Delayed & Stale Element */}
          <div className="pt-3 border-t border-slate-800 space-y-2">
            <div className="text-xs font-semibold">Explicit Wait &amp; Stale Element Practice</div>
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                data-testid="btn-trigger-delayed"
                onClick={() => {
                  setDelayedVisible(false);
                  setTimeout(() => setDelayedVisible(true), 1200);
                }}
                className="px-3 py-1 rounded bg-indigo-600 text-white text-xs"
              >
                Show Element in 1.2s
              </button>
              <button
                type="button"
                data-testid="btn-remount-stale"
                onClick={() => setStaleGen((g) => g + 1)}
                className="px-3 py-1 rounded bg-amber-600 text-white text-xs"
              >
                Replace DOM Node (Stale Element)
              </button>
            </div>
            {delayedVisible && (
              <div
                data-testid="delayed-element-badge"
                className="p-2 rounded bg-emerald-950/50 border border-emerald-700 text-xs text-emerald-300"
              >
                Delayed Element Appeared!
              </div>
            )}
            <div
              key={staleGen}
              data-testid="stale-target-node"
              className="p-2 rounded bg-slate-950 border border-slate-800 text-xs font-mono"
            >
              DOM Generation #{staleGen}
            </div>
          </div>
        </div>

        {/* Mouse Gestures & Hover */}
        <div className={`rounded-xl border p-5 space-y-4 relative ${cardClass}`}>
          <h2 className="font-semibold text-base">Double-Click, Right-Click &amp; Hover Menu</h2>
          <div className="flex flex-wrap items-center gap-3">
            <button
              type="button"
              data-testid="btn-double-click"
              onDoubleClick={() => setDblCount((c) => c + 1)}
              className="px-3 py-2 rounded-lg bg-purple-600 text-white text-xs font-medium"
            >
              Double-Click Me (<span data-testid="dblclick-count">{dblCount}</span>)
            </button>

            <div className="relative group inline-block">
              <button
                type="button"
                data-testid="hover-menu-trigger"
                className="px-3 py-2 rounded-lg border border-slate-700 text-xs"
              >
                Hover for Tooltip &amp; Menu
              </button>
              <div
                data-testid="hover-menu-dropdown"
                className="hidden group-hover:block absolute left-0 mt-1 w-44 rounded-lg border border-slate-700 bg-slate-900 p-2 text-xs shadow-xl z-20"
              >
                <div className="text-slate-400 mb-1">Hover Menu</div>
                <button
                  type="button"
                  data-testid="hover-menu-item"
                  onClick={() => pushToast('Hover menu item clicked', 'info')}
                  className="w-full text-left px-2 py-1 rounded hover:bg-indigo-600"
                >
                  Trigger Hover Action
                </button>
              </div>
            </div>
          </div>

          <div
            data-testid="context-menu-zone"
            onContextMenu={(e) => {
              e.preventDefault();
              setCtxMenu({ x: e.nativeEvent.offsetX, y: e.nativeEvent.offsetY });
            }}
            className="h-28 rounded-lg border border-dashed border-slate-700 flex items-center justify-center text-xs text-slate-400 relative select-none"
          >
            <span data-testid="context-menu-status">{ctxAction}</span>
            {ctxMenu && (
              <div
                data-testid="custom-context-menu"
                style={{ left: ctxMenu.x, top: ctxMenu.y }}
                className="absolute z-30 w-40 rounded-lg border border-slate-700 bg-slate-900 py-1 shadow-xl text-xs"
              >
                <button
                  type="button"
                  data-testid="ctx-action-inspect"
                  onClick={() => setCtxAction('Executed: Inspect Payload')}
                  className="w-full text-left px-3 py-1.5 hover:bg-indigo-600"
                >
                  Inspect Payload
                </button>
                <button
                  type="button"
                  data-testid="ctx-action-copy"
                  onClick={() => setCtxAction('Executed: Copy Selector')}
                  className="w-full text-left px-3 py-1.5 hover:bg-indigo-600"
                >
                  Copy Selector
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Shadow DOM */}
      <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
        <h2 className="font-semibold text-base">Shadow DOM Web Components (Open &amp; Closed)</h2>
        <ShadowDomLab />
      </div>

      {/* Canvas, SVG & Media */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
        <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
          <div className="flex items-center justify-between">
            <h2 className="font-semibold text-sm">HTML5 &lt;canvas&gt; Pad</h2>
            <button
              type="button"
              data-testid="btn-clear-canvas"
              onClick={() => {
                const ctx = canvasRef.current?.getContext('2d');
                if (ctx && canvasRef.current) {
                  ctx.clearRect(0, 0, canvasRef.current.width, canvasRef.current.height);
                  setCanvasPoints(0);
                }
              }}
              className="text-xs text-slate-400 hover:text-white"
            >
              Clear ({canvasPoints} pts)
            </button>
          </div>
          <canvas
            ref={canvasRef}
            data-testid="drawing-canvas"
            width={280}
            height={140}
            onMouseDown={(e) => {
              drawingRef.current = true;
              drawCanvasPoint(e);
            }}
            onMouseMove={drawCanvasPoint}
            onMouseUp={() => {
              drawingRef.current = false;
            }}
            onMouseLeave={() => {
              drawingRef.current = false;
            }}
            className="w-full rounded-lg border border-slate-700 bg-slate-950 cursor-crosshair"
          />
        </div>

        <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
          <h2 className="font-semibold text-sm">Clickable SVG Chart</h2>
          <svg
            data-testid="interactive-svg-chart"
            viewBox="0 0 240 120"
            className="w-full h-32 bg-slate-950 rounded-lg border border-slate-800 p-2"
          >
            {[
              { name: 'GET', h: 90, x: 20, fill: '#6366f1' },
              { name: 'POST', h: 70, x: 75, fill: '#10b981' },
              { name: 'PUT', h: 45, x: 130, fill: '#f59e0b' },
              { name: 'DELETE', h: 30, x: 185, fill: '#f43f5e' },
            ].map((bar) => (
              <g
                key={bar.name}
                data-testid={`svg-bar-${bar.name}`}
                onClick={() => setSelectedBar(`${bar.name} (${bar.h}%)`)}
                className="cursor-pointer"
              >
                <rect x={bar.x} y={105 - bar.h} width={35} height={bar.h} rx={4} fill={bar.fill} />
                <text x={bar.x + 4} y={118} fill="#94a3b8" fontSize="9">
                  {bar.name}
                </text>
              </g>
            ))}
          </svg>
          <div className="text-xs font-mono">
            Selected SVG Bar: <strong data-testid="svg-selected-bar">{selectedBar}</strong>
          </div>
        </div>

        <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
          <h2 className="font-semibold text-sm">Audio Player &amp; Media Events</h2>
          <audio
            controls
            data-testid="audio-player"
            src={audioSrc}
            onPlay={() => setMediaLog((l) => ['audio:play', ...l.slice(0, 4)])}
            onPause={() => setMediaLog((l) => ['audio:pause', ...l.slice(0, 4)])}
            onEnded={() => setMediaLog((l) => ['audio:ended', ...l.slice(0, 4)])}
            className="w-full"
          />
          <div data-testid="media-event-log" className="text-xs font-mono text-slate-400">
            Events: {mediaLog.length ? mediaLog.join(' → ') : 'waiting...'}
          </div>
        </div>
      </div>

      {/* Clipboard, Geolocation, Network, Keyboard */}
      <div className={`rounded-xl border p-5 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4 ${cardClass}`}>
        <div className="space-y-2">
          <div className="text-xs font-semibold flex items-center gap-1">
            <Copy className="w-3.5 h-3.5" /> Clipboard API
          </div>
          <input
            data-testid="clipboard-source-input"
            value={clipText}
            onChange={(e) => setClipText(e.target.value)}
            className={`w-full px-2 py-1 rounded border text-xs ${inputClass}`}
          />
          <button
            type="button"
            data-testid="btn-copy-clipboard"
            onClick={async () => {
              try {
                await navigator.clipboard.writeText(clipText);
                pushToast('Copied to clipboard', 'success');
              } catch {
                pushToast('Clipboard permission denied', 'warning');
              }
            }}
            className="px-2.5 py-1 rounded bg-indigo-600 text-white text-xs"
          >
            Copy Text
          </button>
        </div>

        <div className="space-y-2">
          <div className="text-xs font-semibold flex items-center gap-1">
            <MapPin className="w-3.5 h-3.5" /> Geolocation API
          </div>
          <button
            type="button"
            data-testid="btn-get-geolocation"
            onClick={() => {
              navigator.geolocation.getCurrentPosition(
                (pos) =>
                  setGeoText(
                    `${pos.coords.latitude.toFixed(4)}, ${pos.coords.longitude.toFixed(4)}`
                  ),
                (err) => setGeoText(`Error: ${err.message}`)
              );
            }}
            className="px-2.5 py-1 rounded border border-slate-700 text-xs"
          >
            Read Coordinates
          </button>
          <div data-testid="geolocation-output" className="text-xs font-mono text-slate-400">
            {geoText}
          </div>
        </div>

        <div className="space-y-2">
          <div className="text-xs font-semibold flex items-center gap-1">
            <Keyboard className="w-3.5 h-3.5" /> Keyboard Inspector
          </div>
          <input
            data-testid="keyboard-inspector-input"
            readOnly
            value={lastKey}
            onKeyDown={(e) => {
              e.preventDefault();
              setLastKey(
                `key="${e.key}" code="${e.code}" ctrl=${e.ctrlKey} shift=${e.shiftKey} alt=${e.altKey}`
              );
            }}
            className={`w-full px-2 py-1 rounded border text-xs font-mono ${inputClass}`}
          />
        </div>

        <div className="space-y-2">
          <div className="text-xs font-semibold flex items-center gap-1">
            <Wifi className="w-3.5 h-3.5" /> Network Status
          </div>
          <div
            data-testid="network-online-status"
            className={`text-xs font-mono px-2.5 py-1.5 rounded border inline-block ${
              online
                ? 'border-emerald-700 bg-emerald-950/40 text-emerald-300'
                : 'border-rose-700 bg-rose-950/40 text-rose-300'
            }`}
          >
            {online ? 'ONLINE' : 'OFFLINE'}
          </div>
        </div>
      </div>
    </div>
  );
};

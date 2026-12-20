import React, { useEffect, useRef } from 'react';

class TestPodOpenCard extends HTMLElement {
  connectedCallback() {
    if (this.shadowRoot) return;
    const shadow = this.attachShadow({ mode: 'open' });
    shadow.innerHTML = `
      <style>
        .box { padding: 14px; border-radius: 10px; border: 1px solid #334155; background: #0f172a; color: #e2e8f0; font-family: sans-serif; }
        .row { display: flex; gap: 8px; margin-top: 8px; }
        input { padding: 6px 8px; border-radius: 6px; border: 1px solid #475569; background: #020617; color: #fff; font-size: 12px; flex: 1; }
        button { padding: 6px 12px; border-radius: 6px; border: none; background: #4f46e5; color: #fff; font-size: 12px; cursor: pointer; }
        .out { margin-top: 8px; font-size: 12px; font-family: monospace; color: #34d399; }
      </style>
      <div class="box">
        <div style="font-weight:600;font-size:13px;">Open Shadow DOM (&lt;testpod-open-card&gt;)</div>
        <div class="row">
          <input id="shadow-input" data-testid="shadow-open-input" placeholder="Type inside open shadow DOM..." />
          <button id="shadow-btn" data-testid="shadow-open-btn" type="button">Apply</button>
        </div>
        <div class="out" id="shadow-out" data-testid="shadow-open-output">Waiting...</div>
      </div>
    `;
    const btn = shadow.getElementById('shadow-btn');
    const inp = shadow.getElementById('shadow-input') as HTMLInputElement | null;
    const out = shadow.getElementById('shadow-out');
    btn?.addEventListener('click', () => {
      if (out) out.textContent = `Open Shadow Value: ${inp?.value || '(empty)'}`;
    });
  }
}

class TestPodClosedCard extends HTMLElement {
  private _root: ShadowRoot | null = null;
  connectedCallback() {
    if (this._root) return;
    const shadow = this.attachShadow({ mode: 'closed' });
    this._root = shadow;
    shadow.innerHTML = `
      <style>
        .box { padding: 14px; border-radius: 10px; border: 1px solid #7c2d12; background: #1c1917; color: #fed7aa; font-family: sans-serif; }
        button { margin-top: 8px; padding: 6px 12px; border-radius: 6px; border: none; background: #ea580c; color: #fff; font-size: 12px; cursor: pointer; }
        span { margin-left: 8px; font-family: monospace; font-size: 12px; }
      </style>
      <div class="box">
        <div style="font-weight:600;font-size:13px;">Closed Shadow DOM (&lt;testpod-closed-card&gt;)</div>
        <button id="closed-btn" type="button">Increment Closed Counter</button>
        <span id="closed-count">0</span>
      </div>
    `;
    let count = 0;
    const btn = shadow.getElementById('closed-btn');
    const span = shadow.getElementById('closed-count');
    btn?.addEventListener('click', () => {
      count += 1;
      if (span) span.textContent = String(count);
    });
  }
}

if (typeof window !== 'undefined') {
  if (!customElements.get('testpod-open-card')) {
    customElements.define('testpod-open-card', TestPodOpenCard);
  }
  if (!customElements.get('testpod-closed-card')) {
    customElements.define('testpod-closed-card', TestPodClosedCard);
  }
}

export const ShadowDomLab: React.FC = () => {
  const openHostRef = useRef<HTMLDivElement | null>(null);
  const closedHostRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (openHostRef.current && openHostRef.current.childElementCount === 0) {
      openHostRef.current.appendChild(document.createElement('testpod-open-card'));
    }
    if (closedHostRef.current && closedHostRef.current.childElementCount === 0) {
      closedHostRef.current.appendChild(document.createElement('testpod-closed-card'));
    }
  }, []);

  return (
    <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
      <div ref={openHostRef} data-testid="shadow-open-host" />
      <div ref={closedHostRef} data-testid="shadow-closed-host" />
    </div>
  );
};

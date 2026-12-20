import React, { useCallback, useEffect, useState } from 'react';
import { ExternalLink, Play, Plus, Trash2, Webhook } from 'lucide-react';
import { apiRequest } from '../lib/api';
import { useTestMode } from '../lib/testMode';

interface WebhookSub {
  id: string;
  name: string;
  target_url: string;
  secret: string;
  events: string[];
  active: boolean;
}

interface WebhookDelivery {
  id: string;
  event_type: string;
  x_timestamp: string;
  x_signature_256: string;
  status_code: number;
  attempts: number;
  succeeded: boolean;
  response_preview: string;
  created_at: string;
}

const SOAP_GET_ORDER = `<?xml version="1.0" encoding="UTF-8"?>
<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
  <soap:Body>
    <GetOrderStatus xmlns="http://testpod.local/soap">
      <orderId>ORD-2026-99</orderId>
    </GetOrderStatus>
  </soap:Body>
</soap:Envelope>`;

const SOAP_CALC_TOTAL = `<?xml version="1.0" encoding="UTF-8"?>
<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
  <soap:Body>
    <CalculateTotal xmlns="http://testpod.local/soap">
      <price>49.95</price>
      <quantity>3</quantity>
    </CalculateTotal>
  </soap:Body>
</soap:Envelope>`;

export const SoapWebhooksLab: React.FC = () => {
  const { namespace, theme, pushToast } = useTestMode();
  const [soapXml, setSoapXml] = useState(SOAP_GET_ORDER);
  const [soapResponse, setSoapResponse] = useState('Execute a SOAP request to view XML response.');
  const [soapStatus, setSoapStatus] = useState<number | null>(null);

  const [subs, setSubs] = useState<WebhookSub[]>([]);
  const [deliveries, setDeliveries] = useState<WebhookDelivery[]>([]);
  const [whName, setWhName] = useState('Order Events Hook');
  const [whUrl, setWhUrl] = useState('/api/v1/webhooks/receiver');
  const [whEvent, setWhEvent] = useState('order.created');

  const loadWebhooks = useCallback(async () => {
    const [sRes, dRes] = await Promise.all([
      apiRequest<WebhookSub[]>('/api/v1/webhooks', { namespace }),
      apiRequest<WebhookDelivery[]>('/api/v1/webhooks/deliveries', { namespace }),
    ]);
    if (sRes.ok && sRes.data) setSubs(sRes.data);
    if (dRes.ok && dRes.data) setDeliveries(dRes.data);
  }, [namespace]);

  useEffect(() => {
    loadWebhooks();
  }, [loadWebhooks]);

  const sendSoap = async () => {
    const res = await apiRequest('/soap', {
      method: 'POST',
      namespace,
      headers: { 'Content-Type': 'text/xml; charset=utf-8' },
      body: soapXml,
    });
    setSoapStatus(res.status);
    setSoapResponse(res.bodyText);
  };

  const createWebhook = async (e: React.FormEvent) => {
    e.preventDefault();
    const res = await apiRequest('/api/v1/webhooks', {
      method: 'POST',
      namespace,
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name: whName, target_url: whUrl }),
    });
    if (res.ok) {
      pushToast('Webhook subscription created', 'success');
      loadWebhooks();
    }
  };

  const fireWebhook = async (sub: WebhookSub, simStatus: number) => {
    const res = await apiRequest(`/api/v1/webhooks/${sub.id}/trigger`, {
      method: 'POST',
      namespace,
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        event_type: whEvent,
        payload: { orderId: Math.floor(Math.random() * 9000 + 1000), event: whEvent },
        simulate_status_code: simStatus,
      }),
    });
    if (res.ok) {
      pushToast(simStatus < 300 ? 'Signed webhook delivered (2xx)' : 'Simulated retry/backoff failure', simStatus < 300 ? 'success' : 'warning');
      loadWebhooks();
    }
  };

  const cardClass =
    theme === 'dark' ? 'bg-slate-900/60 border-slate-800' : 'bg-white border-slate-200';
  const inputClass =
    theme === 'dark'
      ? 'bg-slate-950 border-slate-700 text-slate-100'
      : 'bg-white border-slate-300 text-slate-900';

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold">SOAP / WSDL &amp; Webhook Simulator Lab</h1>
          <p className="text-sm text-slate-400 mt-1">
            Practice SOAP 1.1/1.2 XML envelopes, WSDL discovery, SOAP Faults, and HMAC-SHA256 signed webhook deliveries with retry tracking.
          </p>
        </div>
        <a
          href="/soap?wsdl"
          target="_blank"
          rel="noreferrer"
          className="px-3 py-1.5 rounded-lg border border-slate-700 text-xs flex items-center gap-1 hover:bg-slate-800"
        >
          Open WSDL (`/soap?wsdl`) <ExternalLink className="w-3.5 h-3.5" />
        </a>
      </div>

      {/* SOAP Section */}
      <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="font-semibold text-base">SOAP 1.1/1.2 Envelope Runner (`POST /soap`)</h2>
          <div className="flex gap-2 text-xs">
            <button
              type="button"
              onClick={() => setSoapXml(SOAP_GET_ORDER)}
              className="px-2.5 py-1 rounded border border-slate-700"
            >
              GetOrderStatus
            </button>
            <button
              type="button"
              onClick={() => setSoapXml(SOAP_CALC_TOTAL)}
              className="px-2.5 py-1 rounded border border-slate-700"
            >
              CalculateTotal
            </button>
            <button
              type="button"
              data-testid="btn-send-soap"
              onClick={sendSoap}
              className="px-3 py-1 rounded bg-indigo-600 text-white font-semibold flex items-center gap-1"
            >
              <Play className="w-3.5 h-3.5" /> Send SOAP
            </button>
          </div>
        </div>

        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          <textarea
            data-testid="soap-request-textarea"
            rows={9}
            value={soapXml}
            onChange={(e) => setSoapXml(e.target.value)}
            className={`w-full px-3 py-2 rounded-lg border text-xs font-mono ${inputClass}`}
          />
          <div className="space-y-1">
            {soapStatus !== null && (
              <div className="text-xs font-mono">
                Status:{' '}
                <strong className={soapStatus < 400 ? 'text-emerald-400' : 'text-rose-400'}>
                  {soapStatus}
                </strong>
              </div>
            )}
            <pre
              data-testid="soap-response-output"
              className="p-3 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono overflow-auto h-48 text-cyan-300"
            >
              {soapResponse}
            </pre>
          </div>
        </div>
      </div>

      {/* Webhooks Section */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
          <h2 className="font-semibold text-base flex items-center gap-2">
            <Webhook className="w-4 h-4 text-emerald-400" /> Webhook Subscriptions
          </h2>
          <form onSubmit={createWebhook} className="space-y-2">
            <div className="grid grid-cols-2 gap-2">
              <input
                value={whName}
                onChange={(e) => setWhName(e.target.value)}
                placeholder="Subscription name"
                className={`px-2.5 py-1.5 rounded border text-xs ${inputClass}`}
              />
              <input
                value={whEvent}
                onChange={(e) => setWhEvent(e.target.value)}
                placeholder="Event type"
                className={`px-2.5 py-1.5 rounded border text-xs font-mono ${inputClass}`}
              />
            </div>
            <div className="flex gap-2">
              <input
                value={whUrl}
                onChange={(e) => setWhUrl(e.target.value)}
                placeholder="Target URL"
                className={`flex-1 px-2.5 py-1.5 rounded border text-xs font-mono ${inputClass}`}
              />
              <button
                type="submit"
                data-testid="btn-create-webhook"
                className="px-3 py-1.5 rounded bg-emerald-600 text-white text-xs flex items-center gap-1"
              >
                <Plus className="w-3.5 h-3.5" /> Add
              </button>
            </div>
          </form>

          <div className="divide-y divide-slate-800 text-xs">
            {subs.map((s) => (
              <div key={s.id} className="py-2.5 space-y-1.5">
                <div className="flex items-center justify-between">
                  <span className="font-semibold">{s.name}</span>
                  <button
                    type="button"
                    onClick={async () => {
                      await apiRequest(`/api/v1/webhooks/${s.id}`, { method: 'DELETE', namespace });
                      loadWebhooks();
                    }}
                    className="text-rose-400"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
                <div className="font-mono text-[11px] text-slate-400 truncate">
                  {s.target_url} • secret: {s.secret.slice(0, 14)}...
                </div>
                <div className="flex gap-2">
                  <button
                    type="button"
                    onClick={() => fireWebhook(s, 200)}
                    className="px-2 py-1 rounded bg-indigo-600 text-white text-[11px]"
                  >
                    Fire (200 OK)
                  </button>
                  <button
                    type="button"
                    onClick={() => fireWebhook(s, 503)}
                    className="px-2 py-1 rounded bg-amber-600 text-white text-[11px]"
                  >
                    Simulate 503 Retry
                  </button>
                </div>
              </div>
            ))}
            {subs.length === 0 && (
              <div className="py-4 text-center text-slate-400">No webhook subscriptions yet.</div>
            )}
          </div>
        </div>

        <div className={`rounded-xl border p-5 space-y-3 ${cardClass}`}>
          <h2 className="font-semibold text-base">Signed Delivery Outbox ({deliveries.length})</h2>
          <div className="space-y-2 max-h-80 overflow-y-auto text-xs font-mono">
            {deliveries.map((d) => (
              <div key={d.id} className="p-2.5 rounded-lg bg-slate-950/60 border border-slate-800 space-y-1">
                <div className="flex justify-between">
                  <span className="text-indigo-400">{d.event_type}</span>
                  <span className={d.succeeded ? 'text-emerald-400' : 'text-rose-400'}>
                    HTTP {d.status_code} ({d.attempts} try)
                  </span>
                </div>
                <div className="text-[11px] text-slate-400 truncate">{d.x_signature_256}</div>
                <div className="text-[11px] text-slate-500 font-sans">{d.response_preview}</div>
              </div>
            ))}
            {deliveries.length === 0 && (
              <div className="py-6 text-center text-slate-400 font-sans">
                No deliveries fired yet.
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};

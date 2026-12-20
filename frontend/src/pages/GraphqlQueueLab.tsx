import React, { useCallback, useEffect, useState } from 'react';
import {
  Braces,
  ExternalLink,
  Layers,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  Send,
  Trash2,
} from 'lucide-react';
import { apiRequest } from '../lib/api';
import { useTestMode } from '../lib/testMode';

interface QueueSummary {
  id: string;
  name: string;
  description: string;
  max_retries: number;
  visibility_timeout_secs: number;
  dlq_enabled: boolean;
  ready_count: number;
  inflight_count: number;
  acked_count: number;
  dlq_count: number;
}

interface QueueMessage {
  id: string;
  payload: unknown;
  status: string;
  priority: number;
  attempts: number;
  max_retries: number;
  dedup_key?: string;
  receipt_handle?: string;
  last_error?: string;
  created_at: string;
}

const GRAPHQL_PRESETS: Record<string, { label: string; query: string; variables: string }> = {
  health: {
    label: 'Health Check',
    query: `query Health {\n  health {\n    status\n    postgres\n    namespace\n    timestamp\n  }\n}`,
    variables: '{}',
  },
  items: {
    label: 'List Items',
    query: `query Items($limit: Int!) {\n  items(limit: $limit) {\n    id\n    title\n    category\n    status\n    priority\n    amount\n    etag\n  }\n}`,
    variables: '{\n  "limit": 10\n}',
  },
  createItem: {
    label: 'Create Item',
    query: `mutation CreateItem($title: String!, $amount: Float!) {\n  createItem(input: { title: $title, category: "graphql", status: "active", priority: 2, amount: $amount, tags: ["gql"] }) {\n    id\n    title\n    etag\n  }\n}`,
    variables: '{\n  "title": "GraphQL Practice Record",\n  "amount": 49.99\n}',
  },
  queues: {
    label: 'List Queues',
    query: `query Queues {\n  queues {\n    name\n    readyCount\n    inflightCount\n    ackedCount\n    dlqCount\n    maxRetries\n  }\n}`,
    variables: '{}',
  },
  publishMsg: {
    label: 'Publish Queue Msg',
    query: `mutation Publish($queueName: String!, $payloadJson: String!) {\n  publishMessage(queueName: $queueName, payloadJson: $payloadJson, priority: 3) {\n    id\n    status\n    priority\n  }\n}`,
    variables: '{\n  "queueName": "orders-events",\n  "payloadJson": "{\\"event\\":\\"order.created\\",\\"id\\":77}"\n}',
  },
  me: {
    label: 'Who Am I (Auth)',
    query: `query WhoAmI {\n  me {\n    scheme\n    subject\n    username\n    role\n    scopes\n  }\n}`,
    variables: '{}',
  },
};

export const GraphqlQueueLab: React.FC = () => {
  const { namespace, theme, pushToast, jwtToken, apiKey } = useTestMode();
  const [tab, setTab] = useState<'queue' | 'graphql'>('queue');

  // Queue state
  const [queues, setQueues] = useState<QueueSummary[]>([]);
  const [activeQueue, setActiveQueue] = useState<string>('orders-events');
  const [messages, setMessages] = useState<QueueMessage[]>([]);
  const [statusFilter, setStatusFilter] = useState<string>('');
  const [newQueueName, setNewQueueName] = useState('payments-jobs');
  const [msgPayload, setMsgPayload] = useState('{\n  "event": "payment.authorized",\n  "orderId": 402,\n  "amount": 129.5\n}');
  const [msgPriority, setMsgPriority] = useState(5);
  const [msgDelay, setMsgDelay] = useState(0);
  const [msgDedup, setMsgDedup] = useState('');
  const [lastConsumed, setLastConsumed] = useState<QueueMessage | null>(null);

  // GraphQL state
  const [gqlQuery, setGqlQuery] = useState(GRAPHQL_PRESETS.items.query);
  const [gqlVars, setGqlVars] = useState(GRAPHQL_PRESETS.items.variables);
  const [gqlAuth, setGqlAuth] = useState<'none' | 'api_key' | 'bearer' | 'basic'>('none');
  const [gqlResult, setGqlResult] = useState<string>('Run a GraphQL query or mutation to see the response.');
  const [gqlTiming, setGqlTiming] = useState<number | null>(null);

  const loadQueues = useCallback(async () => {
    const res = await apiRequest<QueueSummary[]>('/api/v1/queues', { namespace });
    if (res.ok && res.data) {
      setQueues(res.data);
      if (res.data.length > 0 && !res.data.some((q) => q.name === activeQueue)) {
        setActiveQueue(res.data[0].name);
      }
    }
  }, [namespace, activeQueue]);

  const loadMessages = useCallback(async () => {
    if (!activeQueue) return;
    const qs = statusFilter ? `?status=${encodeURIComponent(statusFilter)}` : '';
    const res = await apiRequest<QueueMessage[]>(
      `/api/v1/queues/${encodeURIComponent(activeQueue)}/messages${qs}`,
      { namespace }
    );
    if (res.ok && res.data) setMessages(res.data);
  }, [namespace, activeQueue, statusFilter]);

  useEffect(() => {
    loadQueues();
  }, [loadQueues]);

  useEffect(() => {
    loadMessages();
  }, [loadMessages]);

  const createQueue = async (e: React.FormEvent) => {
    e.preventDefault();
    const res = await apiRequest('/api/v1/queues', {
      method: 'POST',
      namespace,
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        name: newQueueName,
        description: 'Created from Queue Workbench',
        max_retries: 3,
        visibility_timeout_secs: 30,
        dlq_enabled: true,
      }),
    });
    if (res.ok) {
      pushToast(`Queue "${newQueueName}" ready`, 'success');
      setActiveQueue(newQueueName.trim().toLowerCase());
      loadQueues();
    } else {
      pushToast('Failed to create queue', 'error', res.bodyText);
    }
  };

  const publishMsg = async () => {
    let parsed: unknown;
    try {
      parsed = JSON.parse(msgPayload);
    } catch {
      pushToast('Message payload must be valid JSON', 'error');
      return;
    }
    const res = await apiRequest(`/api/v1/queues/${encodeURIComponent(activeQueue)}/publish`, {
      method: 'POST',
      namespace,
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        payload: parsed,
        priority: Number(msgPriority),
        delay_secs: Number(msgDelay),
        dedup_key: msgDedup.trim() || undefined,
      }),
    });
    if (res.ok) {
      pushToast('Message published to queue', 'success');
      loadQueues();
      loadMessages();
    } else {
      pushToast('Publish failed', 'error', res.bodyText);
    }
  };

  const consumeOne = async () => {
    const res = await apiRequest<{ count: number; messages: QueueMessage[] }>(
      `/api/v1/queues/${encodeURIComponent(activeQueue)}/consume`,
      {
        method: 'POST',
        namespace,
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ batch_size: 1 }),
      }
    );
    if (res.ok && res.data && res.data.messages.length > 0) {
      setLastConsumed(res.data.messages[0]);
      pushToast('Consumed 1 message (status: inflight)', 'info');
    } else {
      setLastConsumed(null);
      pushToast('No ready messages available', 'warning');
    }
    loadQueues();
    loadMessages();
  };

  const ackMsg = async (m: QueueMessage) => {
    const res = await apiRequest(
      `/api/v1/queues/${encodeURIComponent(activeQueue)}/messages/${m.id}/ack`,
      {
        method: 'POST',
        namespace,
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ receipt_handle: m.receipt_handle }),
      }
    );
    if (res.ok) {
      pushToast('Message acknowledged (acked)', 'success');
      if (lastConsumed?.id === m.id) setLastConsumed(null);
      loadQueues();
      loadMessages();
    }
  };

  const nackMsg = async (m: QueueMessage, forceDlq = false) => {
    const res = await apiRequest(
      `/api/v1/queues/${encodeURIComponent(activeQueue)}/messages/${m.id}/nack`,
      {
        method: 'POST',
        namespace,
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          receipt_handle: m.receipt_handle,
          error: forceDlq ? 'forced_dlq_from_ui' : 'simulated_consumer_failure',
          force_dlq: forceDlq,
        }),
      }
    );
    if (res.ok) {
      pushToast(forceDlq ? 'Moved to Dead-Letter Queue' : 'NACKed (requeued or DLQ)', 'warning');
      if (lastConsumed?.id === m.id) setLastConsumed(null);
      loadQueues();
      loadMessages();
    }
  };

  const runGraphql = async () => {
    let variables: unknown = {};
    try {
      variables = gqlVars.trim() ? JSON.parse(gqlVars) : {};
    } catch {
      pushToast('Variables must be valid JSON', 'error');
      return;
    }
    const hdrs: Record<string, string> = { 'Content-Type': 'application/json' };
    if (gqlAuth === 'api_key') hdrs['X-API-Key'] = apiKey || 'tpk_demo_testpod_key_2026';
    if (gqlAuth === 'bearer') hdrs['Authorization'] = `Bearer ${jwtToken}`;
    if (gqlAuth === 'basic') hdrs['Authorization'] = `Basic ${btoa('tester:TestPod@123')}`;

    const res = await apiRequest('/graphql', {
      method: 'POST',
      namespace,
      headers: hdrs,
      body: JSON.stringify({ query: gqlQuery, variables }),
    });
    setGqlTiming(res.durationMs);
    setGqlResult(
      res.data ? JSON.stringify(res.data, null, 2) : res.bodyText
    );
  };

  const cardClass =
    theme === 'dark' ? 'bg-slate-900/60 border-slate-800' : 'bg-white border-slate-200';
  const inputClass =
    theme === 'dark'
      ? 'bg-slate-950 border-slate-700 text-slate-100'
      : 'bg-white border-slate-300 text-slate-900';

  const currentQueue = queues.find((q) => q.name === activeQueue);

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold">Message Queue &amp; GraphQL Studio</h1>
          <p className="text-sm text-slate-400 mt-1">
            Durable PostgreSQL `SKIP LOCKED` queues (ACK/NACK, retries, DLQ, dedup, visibility timeout) &amp; `async-graphql` API with built-in GraphiQL IDE.
          </p>
        </div>
        <div className="flex flex-wrap gap-2 text-xs">
          <a
            href="/graphql"
            target="_blank"
            rel="noreferrer"
            className="px-3 py-1.5 rounded-lg border border-slate-700 hover:bg-slate-800 flex items-center gap-1"
          >
            GraphiQL IDE <ExternalLink className="w-3.5 h-3.5" />
          </a>
          <a
            href="/graphql/schema.sdl"
            target="_blank"
            rel="noreferrer"
            className="px-3 py-1.5 rounded-lg border border-slate-700 hover:bg-slate-800 flex items-center gap-1"
          >
            schema.sdl <ExternalLink className="w-3.5 h-3.5" />
          </a>
          <a
            href="/api/v1/openapi.json"
            target="_blank"
            rel="noreferrer"
            className="px-3 py-1.5 rounded-lg border border-slate-700 hover:bg-slate-800 flex items-center gap-1"
          >
            OpenAPI 3.1 <ExternalLink className="w-3.5 h-3.5" />
          </a>
        </div>
      </div>

      {/* Tabs */}
      <div className="flex gap-2 border-b border-slate-800 pb-2">
        <button
          type="button"
          data-testid="tab-queue-workbench"
          onClick={() => setTab('queue')}
          className={`px-4 py-1.5 rounded-lg text-xs font-semibold flex items-center gap-1.5 ${
            tab === 'queue' ? 'bg-indigo-600 text-white' : 'text-slate-400 hover:bg-slate-800'
          }`}
        >
          <Layers className="w-3.5 h-3.5" /> Message Queue Workbench
        </button>
        <button
          type="button"
          data-testid="tab-graphql-studio"
          onClick={() => setTab('graphql')}
          className={`px-4 py-1.5 rounded-lg text-xs font-semibold flex items-center gap-1.5 ${
            tab === 'graphql' ? 'bg-emerald-600 text-white' : 'text-slate-400 hover:bg-slate-800'
          }`}
        >
          <Braces className="w-3.5 h-3.5" /> GraphQL Studio
        </button>
      </div>

      {tab === 'queue' ? (
        <div className="space-y-5">
          {/* Create & Select Queue */}
          <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
            <div className={`rounded-xl border p-4 space-y-3 ${cardClass}`}>
              <h2 className="font-semibold text-sm">Queues in `{namespace}`</h2>
              <form onSubmit={createQueue} className="flex gap-2">
                <input
                  data-testid="queue-new-name"
                  value={newQueueName}
                  onChange={(e) => setNewQueueName(e.target.value)}
                  className={`flex-1 px-2.5 py-1 rounded border text-xs font-mono ${inputClass}`}
                  placeholder="queue-name"
                  required
                />
                <button
                  type="submit"
                  data-testid="btn-create-queue"
                  className="px-2.5 py-1 rounded bg-indigo-600 text-white text-xs flex items-center gap-1"
                >
                  <Plus className="w-3.5 h-3.5" /> Create
                </button>
              </form>

              <div className="space-y-1.5 max-h-56 overflow-y-auto">
                {queues.map((q) => (
                  <button
                    key={q.id}
                    type="button"
                    data-testid={`select-queue-${q.name}`}
                    onClick={() => setActiveQueue(q.name)}
                    className={`w-full text-left p-2.5 rounded-lg border text-xs ${
                      activeQueue === q.name
                        ? 'border-indigo-500 bg-indigo-500/15'
                        : 'border-slate-800 hover:bg-slate-800/60'
                    }`}
                  >
                    <div className="font-mono font-semibold">{q.name}</div>
                    <div className="flex gap-2 text-[11px] text-slate-400 mt-1">
                      <span className="text-sky-400">ready:{q.ready_count}</span>
                      <span className="text-amber-400">inflight:{q.inflight_count}</span>
                      <span className="text-emerald-400">acked:{q.acked_count}</span>
                      <span className="text-rose-400">dlq:{q.dlq_count}</span>
                    </div>
                  </button>
                ))}
              </div>
            </div>

            {/* Publish & Consume */}
            <div className={`lg:col-span-2 rounded-xl border p-4 space-y-4 ${cardClass}`}>
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h2 className="font-semibold text-sm">
                  Active Queue: <code className="text-indigo-400">{activeQueue}</code>
                </h2>
                <div className="flex flex-wrap gap-2">
                  <button
                    type="button"
                    data-testid="btn-consume-msg"
                    onClick={consumeOne}
                    className="px-3 py-1 rounded bg-emerald-600 text-white text-xs font-medium"
                  >
                    Consume Next (SKIP LOCKED)
                  </button>
                  <button
                    type="button"
                    data-testid="btn-replay-dlq"
                    onClick={async () => {
                      await apiRequest(`/api/v1/queues/${encodeURIComponent(activeQueue)}/dlq/replay`, {
                        method: 'POST',
                        namespace,
                      });
                      loadQueues();
                      loadMessages();
                      pushToast('DLQ messages replayed to ready', 'success');
                    }}
                    className="px-3 py-1 rounded border border-amber-600/60 text-amber-300 text-xs flex items-center gap-1"
                  >
                    <RotateCcw className="w-3 h-3" /> Replay DLQ
                  </button>
                  <button
                    type="button"
                    data-testid="btn-purge-queue"
                    onClick={async () => {
                      await apiRequest(`/api/v1/queues/${encodeURIComponent(activeQueue)}/purge`, {
                        method: 'POST',
                        namespace,
                      });
                      loadQueues();
                      loadMessages();
                    }}
                    className="px-3 py-1 rounded border border-rose-700/60 text-rose-400 text-xs flex items-center gap-1"
                  >
                    <Trash2 className="w-3 h-3" /> Purge
                  </button>
                </div>
              </div>

              {currentQueue && (
                <div className="grid grid-cols-4 gap-2 text-center text-xs font-mono">
                  <div className="p-2 rounded bg-slate-950/60 border border-slate-800">
                    <div className="text-slate-400">READY</div>
                    <div data-testid="queue-count-ready" className="text-lg font-bold text-sky-400">{currentQueue.ready_count}</div>
                  </div>
                  <div className="p-2 rounded bg-slate-950/60 border border-slate-800">
                    <div className="text-slate-400">INFLIGHT</div>
                    <div data-testid="queue-count-inflight" className="text-lg font-bold text-amber-400">{currentQueue.inflight_count}</div>
                  </div>
                  <div className="p-2 rounded bg-slate-950/60 border border-slate-800">
                    <div className="text-slate-400">ACKED</div>
                    <div data-testid="queue-count-acked" className="text-lg font-bold text-emerald-400">{currentQueue.acked_count}</div>
                  </div>
                  <div className="p-2 rounded bg-slate-950/60 border border-slate-800">
                    <div className="text-slate-400">DLQ</div>
                    <div data-testid="queue-count-dlq" className="text-lg font-bold text-rose-400">{currentQueue.dlq_count}</div>
                  </div>
                </div>
              )}

              <div className="space-y-2">
                <textarea
                  data-testid="queue-payload-textarea"
                  rows={3}
                  value={msgPayload}
                  onChange={(e) => setMsgPayload(e.target.value)}
                  className={`w-full px-3 py-2 rounded-lg border text-xs font-mono ${inputClass}`}
                />
                <div className="flex flex-wrap gap-2 items-center text-xs">
                  <label className="flex items-center gap-1">
                    Priority
                    <input
                      type="number"
                      min={1}
                      max={10}
                      value={msgPriority}
                      onChange={(e) => setMsgPriority(Number(e.target.value))}
                      className={`w-14 px-2 py-1 rounded border ${inputClass}`}
                    />
                  </label>
                  <label className="flex items-center gap-1">
                    Delay (s)
                    <input
                      type="number"
                      min={0}
                      value={msgDelay}
                      onChange={(e) => setMsgDelay(Number(e.target.value))}
                      className={`w-16 px-2 py-1 rounded border ${inputClass}`}
                    />
                  </label>
                  <input
                    value={msgDedup}
                    onChange={(e) => setMsgDedup(e.target.value)}
                    placeholder="Optional dedup_key"
                    className={`flex-1 min-w-36 px-2.5 py-1 rounded border font-mono ${inputClass}`}
                  />
                  <button
                    type="button"
                    data-testid="btn-publish-msg"
                    onClick={publishMsg}
                    className="px-3.5 py-1.5 rounded-lg bg-indigo-600 text-white font-semibold flex items-center gap-1"
                  >
                    <Send className="w-3.5 h-3.5" /> Publish
                  </button>
                </div>
              </div>

              {lastConsumed && (
                <div
                  data-testid="consumed-msg-banner"
                  className="p-3 rounded-lg border border-amber-600/50 bg-amber-950/30 space-y-2 text-xs"
                >
                  <div className="flex justify-between font-mono">
                    <span>Consumed ID: <strong>{lastConsumed.id.slice(0, 8)}...</strong></span>
                    <span>Attempts: {lastConsumed.attempts}/{lastConsumed.max_retries}</span>
                  </div>
                  <div className="font-mono text-[11px] text-amber-200 truncate">
                    Receipt: {lastConsumed.receipt_handle}
                  </div>
                  <div className="flex gap-2">
                    <button
                      type="button"
                      data-testid="btn-ack-consumed"
                      onClick={() => ackMsg(lastConsumed)}
                      className="px-3 py-1 rounded bg-emerald-600 text-white"
                    >
                      ACK
                    </button>
                    <button
                      type="button"
                      data-testid="btn-nack-consumed"
                      onClick={() => nackMsg(lastConsumed, false)}
                      className="px-3 py-1 rounded bg-amber-600 text-white"
                    >
                      NACK (Retry)
                    </button>
                    <button
                      type="button"
                      data-testid="btn-dlq-consumed"
                      onClick={() => nackMsg(lastConsumed, true)}
                      className="px-3 py-1 rounded bg-rose-600 text-white"
                    >
                      Force DLQ
                    </button>
                  </div>
                </div>
              )}
            </div>
          </div>

          {/* Messages Table */}
          <div className={`rounded-xl border p-4 space-y-3 ${cardClass}`}>
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-semibold">Queue Messages ({messages.length})</h3>
              <div className="flex gap-2">
                <select
                  value={statusFilter}
                  onChange={(e) => setStatusFilter(e.target.value)}
                  className={`px-2 py-1 rounded border text-xs ${inputClass}`}
                >
                  <option value="">All Statuses</option>
                  <option value="ready">ready</option>
                  <option value="inflight">inflight</option>
                  <option value="acked">acked</option>
                  <option value="dead_letter">dead_letter</option>
                </select>
                <button
                  type="button"
                  onClick={() => {
                    loadQueues();
                    loadMessages();
                  }}
                  className="px-2.5 py-1 rounded border border-slate-700 text-xs flex items-center gap-1"
                >
                  <RefreshCw className="w-3.5 h-3.5" /> Refresh
                </button>
              </div>
            </div>
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs font-mono">
                <thead className="border-b border-slate-800 text-slate-400">
                  <tr>
                    <th className="py-1.5">ID</th>
                    <th className="py-1.5">Status</th>
                    <th className="py-1.5">Prio</th>
                    <th className="py-1.5">Attempts</th>
                    <th className="py-1.5">Payload</th>
                    <th className="py-1.5 text-right">Actions</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70">
                  {messages.map((m) => (
                    <tr key={m.id}>
                      <td className="py-1.5">{m.id.slice(0, 8)}</td>
                      <td className="py-1.5">{m.status}</td>
                      <td className="py-1.5">{m.priority}</td>
                      <td className="py-1.5">{m.attempts}/{m.max_retries}</td>
                      <td className="py-1.5 max-w-xs truncate">{JSON.stringify(m.payload)}</td>
                      <td className="py-1.5 text-right space-x-2">
                        {m.status === 'inflight' && (
                          <>
                            <button type="button" onClick={() => ackMsg(m)} className="text-emerald-400">ACK</button>
                            <button type="button" onClick={() => nackMsg(m, false)} className="text-amber-400">NACK</button>
                          </>
                        )}
                      </td>
                    </tr>
                  ))}
                  {messages.length === 0 && (
                    <tr>
                      <td colSpan={6} className="py-4 text-center text-slate-400 font-sans">
                        No messages in this queue.
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      ) : (
        <div className="space-y-4">
          <div className={`rounded-xl border p-5 space-y-4 ${cardClass}`}>
            <div className="flex flex-wrap gap-1.5">
              {Object.entries(GRAPHQL_PRESETS).map(([key, p]) => (
                <button
                  key={key}
                  type="button"
                  data-testid={`gql-preset-${key}`}
                  onClick={() => {
                    setGqlQuery(p.query);
                    setGqlVars(p.variables);
                  }}
                  className="px-2.5 py-1 rounded border border-slate-700 text-xs hover:bg-slate-800"
                >
                  {p.label}
                </button>
              ))}
            </div>

            <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
              <div>
                <label className="block text-xs mb-1 font-medium">GraphQL Query / Mutation</label>
                <textarea
                  data-testid="gql-query-textarea"
                  rows={10}
                  value={gqlQuery}
                  onChange={(e) => setGqlQuery(e.target.value)}
                  className={`w-full px-3 py-2 rounded-lg border text-xs font-mono ${inputClass}`}
                />
              </div>
              <div className="space-y-3">
                <div>
                  <label className="block text-xs mb-1 font-medium">Variables (JSON)</label>
                  <textarea
                    data-testid="gql-vars-textarea"
                    rows={5}
                    value={gqlVars}
                    onChange={(e) => setGqlVars(e.target.value)}
                    className={`w-full px-3 py-2 rounded-lg border text-xs font-mono ${inputClass}`}
                  />
                </div>
                <div className="flex items-center gap-2">
                  <select
                    data-testid="gql-auth-select"
                    value={gqlAuth}
                    onChange={(e) => setGqlAuth(e.target.value as typeof gqlAuth)}
                    className={`px-2.5 py-1.5 rounded border text-xs ${inputClass}`}
                  >
                    <option value="none">No Auth</option>
                    <option value="api_key">X-API-Key</option>
                    <option value="bearer">Bearer JWT</option>
                    <option value="basic">Basic Auth</option>
                  </select>
                  <button
                    type="button"
                    data-testid="btn-run-graphql"
                    onClick={runGraphql}
                    className="px-4 py-1.5 rounded-lg bg-emerald-600 text-white text-xs font-semibold flex items-center gap-1"
                  >
                    <Play className="w-3.5 h-3.5" /> Execute Query
                  </button>
                  {gqlTiming !== null && (
                    <span className="text-xs font-mono text-slate-400">{gqlTiming} ms</span>
                  )}
                </div>
              </div>
            </div>

            <pre
              data-testid="gql-response-output"
              className="p-3 rounded-lg bg-slate-950 border border-slate-800 text-xs font-mono overflow-auto max-h-80 text-emerald-300"
            >
              {gqlResult}
            </pre>
          </div>
        </div>
      )}
    </div>
  );
};

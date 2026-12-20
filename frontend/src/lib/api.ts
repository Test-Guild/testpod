export interface ApiResponse<T = unknown> {
  ok: boolean;
  status: number;
  statusText: string;
  headers: Record<string, string>;
  bodyText: string;
  data: T | null;
  durationMs: number;
}

export async function apiRequest<T = unknown>(
  path: string,
  options: {
    method?: string;
    headers?: Record<string, string>;
    body?: BodyInit | null;
    namespace?: string;
    credentials?: RequestCredentials;
  } = {}
): Promise<ApiResponse<T>> {
  const start = performance.now();
  const ns = options.namespace || localStorage.getItem('testpod_namespace') || 'default';
  const hdrs: Record<string, string> = {
    'X-Test-Namespace': ns,
    ...(options.headers || {}),
  };

  const res = await fetch(path, {
    method: options.method || 'GET',
    headers: hdrs,
    body: options.body ?? undefined,
    credentials: options.credentials ?? 'include',
  });

  const durationMs = Math.round((performance.now() - start) * 100) / 100;
  const headersOut: Record<string, string> = {};
  res.headers.forEach((v, k) => {
    headersOut[k] = v;
  });

  const bodyText = await res.text();
  let data: T | null = null;
  try {
    data = bodyText ? (JSON.parse(bodyText) as T) : null;
  } catch {
    data = null;
  }

  return {
    ok: res.ok,
    status: res.status,
    statusText: res.statusText,
    headers: headersOut,
    bodyText,
    data,
    durationMs,
  };
}

import http from 'k6/http';
import { check, sleep } from 'k6';

export const options = {
  stages: [
    { duration: '10s', target: 15 },
    { duration: '20s', target: 40 },
    { duration: '10s', target: 0 },
  ],
  insecureSkipTLSVerify: true,
  thresholds: {
    http_req_failed: ['rate<0.02'],
    http_req_duration: ['p(95)<250'],
  },
};

const BASE_URL = __ENV.TESTPOD_URL || 'https://localhost:8443';
const HEADERS = {
  'Content-Type': 'application/json',
  'X-Test-Namespace': 'k6-load-ns',
  'X-Load-Test-Bypass': 'testpod-load-bypass-token',
  'X-API-Key': 'tpk_demo_testpod_key_2026',
};

export default function () {
  const createRes = http.post(
    `${BASE_URL}/api/v1/items`,
    JSON.stringify({
      title: `k6-item-${__VU}-${__ITER}`,
      category: 'performance',
      priority: 2,
      amount: 19.99,
    }),
    { headers: HEADERS }
  );

  check(createRes, {
    'POST /items status 201': (r) => r.status === 201,
  });

  const listRes = http.get(`${BASE_URL}/api/v1/items?page=1&limit=10`, { headers: HEADERS });
  check(listRes, {
    'GET /items status 200': (r) => r.status === 200,
  });

  sleep(0.2);
}

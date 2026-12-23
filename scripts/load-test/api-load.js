import http from "k6/http";
import { check, sleep } from "k6";
import { Counter, Trend, Rate } from "k6/metrics";

/**
 * Smart Clinic & Telemedicine Platform — Sustained Mixed Read/Auth Load Test (k6)
 *
 * Benchmarks live clinic-api -> PgBouncer (transaction pool) -> PostgreSQL 16 (NOBYPASSRLS RLS)
 * + Redis 7 cache across public discovery, DST slot engine, Admin KPIs, and partitioned AuditLogs.
 *
 * Usage (via Docker):
 *   docker run --rm --add-host=host.docker.internal:host-gateway \
 *     -v "${PWD}/scripts/load-test:/scripts:ro" \
 *     -e API_BASE_URL=http://host.docker.internal:8080/api/v1 \
 *     grafana/k6 run /scripts/api-load.js
 */

const BASE_URL = __ENV.API_BASE_URL || "http://host.docker.internal:8080/api/v1";
const ADMIN_EMAIL = __ENV.ADMIN_EMAIL || "admin@alshifa.local";
const DEMO_PASSWORD = __ENV.DEMO_PASSWORD || "ClinicDemo!2026";
const CLINIC_ID = __ENV.CLINIC_ID || "01900000-0000-7000-8000-000000000101";

const discoveryDuration = new Trend("sc_discovery_ms", true);
const slotsDuration = new Trend("sc_slots_ms", true);
const adminKpisDuration = new Trend("sc_admin_kpis_ms", true);
const auditCursorDuration = new Trend("sc_audit_cursor_ms", true);
const ok200Count = new Counter("sc_http_200_total");
const rateLimited429Count = new Counter("sc_http_429_gcra_total");
const serverError5xx = new Counter("sc_http_5xx_total");
const unexpectedErrors = new Rate("sc_unexpected_error_rate");

export const options = {
  stages: [
    { duration: "10s", target: 20 },
    { duration: "20s", target: 50 },
    { duration: "10s", target: 0 },
  ],
  thresholds: {
    sc_unexpected_error_rate: ["rate<0.01"],
    sc_http_5xx_total: ["count==0"],
    http_req_duration: ["p(95)<300", "p(99)<600"],
    sc_slots_ms: ["p(95)<200"],
    sc_admin_kpis_ms: ["p(95)<300"],
  },
};

export function setup() {
  const loginRes = http.post(
    `${BASE_URL}/auth/login`,
    JSON.stringify({ identifier: ADMIN_EMAIL, password: DEMO_PASSWORD }),
    { headers: { "Content-Type": "application/json" } },
  );
  check(loginRes, { "admin setup login 200": (r) => r.status === 200 });
  const token = loginRes.json("access_token");

  const doctorId = __ENV.DOCTOR_ID || "01900000-0000-7000-8000-000000000701";
  const branchId = __ENV.BRANCH_ID || "01900000-0000-7000-8000-000000000201";

  const now = new Date();
  const fromDate = now.toISOString().slice(0, 10);
  const toDate = new Date(now.getTime() + 7 * 86400000).toISOString().slice(0, 10);
  const kpiFrom = new Date(now.getTime() - 30 * 86400000).toISOString().slice(0, 10);

  return { token, doctorId, branchId, fromDate, toDate, kpiFrom };
}

function recordResponse(res, trend) {
  if (res.status === 200) {
    ok200Count.add(1);
    trend.add(res.timings.duration);
    unexpectedErrors.add(0);
  } else if (res.status === 429) {
    rateLimited429Count.add(1);
    unexpectedErrors.add(0);
  } else {
    if (res.status >= 500) serverError5xx.add(1);
    unexpectedErrors.add(1);
  }
}

export default function (data) {
  const simIp = `10.99.${Math.floor(__VU / 250)}.${(__VU % 250) + 1}`;
  const publicHeaders = { "X-Forwarded-For": simIp };
  const adminHeaders = {
    Authorization: `Bearer ${data.token}`,
    "X-Clinic-Id": CLINIC_ID,
    "X-Forwarded-For": simIp,
  };

  // 1. Public doctor discovery (distinct client IP per VU)
  const r1 = http.get(`${BASE_URL}/discovery/doctors?limit=10`, {
    headers: publicHeaders,
    tags: { endpoint: "discovery_doctors" },
  });
  recordResponse(r1, discoveryDuration);

  // 2. DST-safe Slot Engine (Redis 20s read-through cache + sweep-line)
  const r2 = http.get(
    `${BASE_URL}/discovery/doctors/${data.doctorId}/slots?branch_id=${data.branchId}&visit_type=Video&date_from=${data.fromDate}&date_to=${data.toDate}`,
    { headers: publicHeaders, tags: { endpoint: "discovery_slots" } },
  );
  recordResponse(r2, slotsDuration);

  // 3. Authenticated Admin KPIs (RlsDb + PgBouncer transaction pool)
  const r3 = http.get(
    `${BASE_URL}/admin/analytics/kpis?date_from=${data.kpiFrom}&date_to=${data.fromDate}`,
    { headers: adminHeaders, tags: { endpoint: "admin_kpis" } },
  );
  recordResponse(r3, adminKpisDuration);

  // 4. Partitioned AuditLog Explorer (keyset cursor O(log N + K))
  const r4 = http.get(`${BASE_URL}/admin/audit-logs?limit=25`, {
    headers: adminHeaders,
    tags: { endpoint: "audit_logs_cursor" },
  });
  recordResponse(r4, auditCursorDuration);

  sleep(0.25);
}

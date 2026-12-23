import http from "k6/http";
import { check } from "k6";
import { Counter } from "k6/metrics";

/**
 * Smart Clinic & Telemedicine Platform — 50x Concurrent Slot-Contention Test (k6)
 *
 * Fires 50 simultaneous booking requests targeting the EXACT SAME doctor, branch,
 * and slot timestamp. Proves PostgreSQL 16 GiST exclusion (`EXCLUDE USING gist`)
 * guarantees ZERO double-bookings:
 *   - Exactly 1 request returns `201 Created`
 *   - All other contending requests return clean `409 Conflict` (`SLOT_CONFLICT`)
 *   - Zero `500 Internal Server Error` responses
 */

const BASE_URL = __ENV.API_BASE_URL || "http://host.docker.internal:8080/api/v1";
const PATIENT_EMAIL = __ENV.PATIENT_EMAIL || "patient@alshifa.local";
const DEMO_PASSWORD = __ENV.DEMO_PASSWORD || "ClinicDemo!2026";
const CLINIC_ID = __ENV.CLINIC_ID || "01900000-0000-7000-8000-000000000101";

const createdCount = new Counter("booking_created_201");
const conflictCount = new Counter("booking_conflict_409");
const serverErrorCount = new Counter("booking_server_error_5xx");

export const options = {
  scenarios: {
    race_same_slot: {
      executor: "per-vu-iterations",
      vus: 50,
      iterations: 1,
      maxDuration: "30s",
    },
  },
  thresholds: {
    booking_created_201: ["count==1"],
    booking_conflict_409: ["count==49"],
    booking_server_error_5xx: ["count==0"],
  },
};

export function setup() {
  const loginRes = http.post(
    `${BASE_URL}/auth/login`,
    JSON.stringify({ identifier: PATIENT_EMAIL, password: DEMO_PASSWORD }),
    { headers: { "Content-Type": "application/json" } },
  );
  check(loginRes, { "patient login 200": (r) => r.status === 200 });
  const token = loginRes.json("access_token");
  const patientId = loginRes.json("user.patient_id");

  // Ensure patient has signed any pending consents
  const pendingRes = http.get(`${BASE_URL}/consents/pending`, {
    headers: { Authorization: `Bearer ${token}` },
  });
  const pending = pendingRes.json("data") || [];
  for (const tmpl of pending) {
    http.post(
      `${BASE_URL}/consents`,
      JSON.stringify({
        consent_template_id: tmpl.id,
        patient_id: patientId,
        signature_data: "k6-load-test-signature",
      }),
      {
        headers: {
          Authorization: `Bearer ${token}`,
          "Content-Type": "application/json",
        },
      },
    );
  }

  // Target seeded Cardiology specialist (Dr. Khalid Al-Mansoor, Riyadh Olaya Main Hospital)
  const doctorId = __ENV.DOCTOR_ID || "01900000-0000-7000-8000-000000000701";
  const branchId = __ENV.BRANCH_ID || "01900000-0000-7000-8000-000000000201";
  const clinicId = CLINIC_ID;

  const now = new Date();
  const fromDate = new Date(now.getTime() + 86400000).toISOString().slice(0, 10);
  const toDate = new Date(now.getTime() + 14 * 86400000).toISOString().slice(0, 10);

  const slotsRes = http.get(
    `${BASE_URL}/discovery/doctors/${doctorId}/slots?branch_id=${branchId}&visit_type=Video&date_from=${fromDate}&date_to=${toDate}`,
  );
  const slots = slotsRes.json("slots") || [];
  if (slots.length === 0) {
    throw new Error(`No open slots found for doctor ${doctorId} in ${fromDate}..${toDate}`);
  }
  const targetSlot = slots[slots.length - 1];

  return {
    token,
    patientId,
    clinicId,
    doctorId,
    branchId,
    slotStart: targetSlot.start_at,
  };
}

export default function (data) {
  const idemKey = `k6-race-${__VU}-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
  const res = http.post(
    `${BASE_URL}/appointments/checkout`,
    JSON.stringify({
      clinic_id: data.clinicId,
      branch_id: data.branchId,
      doctor_id: data.doctorId,
      visit_type: "Video",
      scheduled_start_at: data.slotStart,
      patient_notes: "Concurrent GiST exclusion load test",
    }),
    {
      headers: {
        Authorization: `Bearer ${data.token}`,
        "X-Clinic-Id": data.clinicId,
        "Idempotency-Key": idemKey,
        "Content-Type": "application/json",
      },
    },
  );

  if (res.status === 201) {
    createdCount.add(1);
  } else if (res.status === 409) {
    conflictCount.add(1);
  } else if (res.status >= 500) {
    serverErrorCount.add(1);
  }

  check(res, {
    "status is 201, 409, or 429 (never 5xx)": (r) =>
      r.status === 201 || r.status === 409 || r.status === 429,
  });
}

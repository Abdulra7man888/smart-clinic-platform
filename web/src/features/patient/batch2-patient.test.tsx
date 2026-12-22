import { renderToString } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

/** Batch 2 Patient Portal — SCR-010..015, 026, 027. Lib mocked to contracts. */
const mocks = vi.hoisted(() => ({
  auth: {
    user: {
      id: "u1", email: "sara@example.com", phone: null, role: "Patient",
      full_name: "Sara Al-Mansour", full_name_ar: "سارة المنصور",
      avatar_url: null, clinic_ids: ["c1"], is_platform_admin: false,
      patient_id: "p1",
    } as Record<string, unknown>,
    isHydrating: false, activeClinicId: "c1", activeBreakGlass: null,
    activePatientProfileId: null as string | null,
    setActiveClinicId: vi.fn(), setActivePatientProfileId: vi.fn(),
    setActiveBreakGlass: vi.fn(), applyAuthResponse: vi.fn(),
    headersCtx: vi.fn((o?: object) => ({ accessToken: "tok", clinicId: "c1", locale: "en", ...o })),
    logout: vi.fn(async () => undefined),
    revokeBreakGlass: vi.fn(async () => undefined),
    workspaceHomeForRole: () => "/patient",
  },
  apiRequest: vi.fn(async () => ({ data: {} })),
}));
vi.mock("@/lib/auth-context", () => ({ useAuth: () => mocks.auth }));
vi.mock("@/lib/theme", () => ({
  useTheme: () => ({
    preference: "Light", resolvedTheme: "light", setPreference: vi.fn(), toggleTheme: vi.fn(),
  }),
}));
vi.mock("@/lib/i18n", () => ({
  useI18n: () => ({
    locale: "en", dir: "ltr", setLocale: vi.fn(), toggleLocale: vi.fn(), t: (k: string) => k,
  }),
}));
vi.mock("next/navigation", () => ({
  useRouter: () => ({ push: vi.fn(), back: vi.fn() }),
  useSearchParams: () => new URLSearchParams(),
}));
vi.mock("@/lib/api-client", () => ({
  apiRequest: mocks.apiRequest,
  ApiClientError: class ApiClientError extends Error {
    problem: { code: string; detail: string; status: number; suggested_slots?: unknown[] };
    constructor(problem: { code: string; detail: string; status: number; suggested_slots?: unknown[] }) {
      super(problem.detail);
      this.problem = problem;
    }
  },
}));

import { PatientHomeScreen } from "./PatientHomeScreen";
import { DoctorsScreen } from "./DoctorsScreen";
import { CheckoutScreen, suggestedSlots } from "./CheckoutScreen";
import { VisitsScreen, isUpcoming } from "./VisitsScreen";
import { TriageScreen, SEVERITIES } from "./TriageScreen";
import { DependentsScreen } from "./DependentsScreen";
import { SlotPicker, extractSlots, slotStart } from "@/features/scheduling/SlotPicker";
import { ApiClientError } from "@/lib/api-client";
import { EMPTY_VITALS_DRAFT, evaluateVitalsRedFlags } from "@/features/ehr-clinical/types";

describe("SCR-010 home + SCR-011 doctors", () => {
  it("renders next visit, quick tiles and summary counts", () => {
    const html = renderToString(
      <PatientHomeScreen
        initialDashboard={{
          next_appointment: {
            id: "a1",
            appointment_number: "APT-101",
            visit_type: "Video",
            scheduled_start_at: "2026-12-22T16:00:00+03:00",
            status: "Scheduled",
          },
          pending_triage_count: 1,
          unpaid_invoices_count: 0,
          active_prescriptions_count: 2,
          unread_notifications_count: 3,
        }}
      />,
    );
    for (const s of ["Check In", "Prescriptions", "Quick Summary", "Find Care", "Profile &amp; Family"]) {
      expect(html).toContain(s);
    }
  });

  it("renders doctor cards with fee, rating and visit filters", () => {
    const html = renderToString(
      <DoctorsScreen
        initialDoctors={[
          {
            id: "d1",
            full_name: "Dr Omar Hassan",
            full_name_ar: null,
            avatar_url: null,
            license_number: "SCFHS-1",
            verification_status: "Approved",
            years_of_experience: 12,
            languages: ["en", "ar"],
            average_rating: 4.9,
            review_count: 128,
            starting_fee: 220,
            currency: "SAR",
            departments: [{ id: "dep1", clinic_id: "c1", branch_id: "b1", name: "Cardiology", name_ar: "القلب", specialty_code: "CARD", description: null, description_ar: null, icon_name: null, is_active: true }],
            branches: [{ id: "b1", clinic_id: "c1", name: "Riyadh", name_ar: "الرياض", code: "RUH", branch_type: "Hybrid", address_line1: null, city: "Riyadh", country_code: "SA", timezone: "Asia/Riyadh", phone: null, operating_hours: {}, is_active: true }],
          },
        ]}
      />,
    );
    for (const s of ["Dr Omar Hassan", "Cardiology", "220", "4.9", "Book Visit", "In-Clinic", "1 Doctors"]) {
      expect(html).toContain(s);
    }
  });
});

describe("SCR-012 slot picker + SCR-013 checkout", () => {
  it("extracts slots from response shapes and renders date strip", () => {
    const slot = { start_at: "2026-12-23T10:00:00+03:00", end_at: "2026-12-23T10:20:00+03:00", buffer_end_at: "2026-12-23T10:25:00+03:00", visit_types: ["Video" as const] };
    expect(extractSlots({ doctor_id: "d1", branch_timezone: "Asia/Riyadh", slots: [slot] })).toHaveLength(1);
    expect(slotStart(slot)).toBe("2026-12-23T10:00:00+03:00");
    const html = renderToString(
      <SlotPicker doctorId="d1" branchId="b1" visitType="Video" selectedSlot={null} onSelectSlot={vi.fn()} />,
    );
    expect(html).toContain("Asia/Riyadh");
  });

  it("renders visit summary, payment methods and extracts 409 suggested slots", () => {
    const html = renderToString(
      <CheckoutScreen
        params={{
          clinicId: "c1", branchId: "b1", doctorId: "d1", doctorName: "Dr Omar Hassan",
          branchName: "Riyadh", visitType: "Video",
          startAt: "2026-12-23T10:00:00+03:00", endAt: "2026-12-23T10:20:00+03:00",
          departmentId: "dep1", fee: "220",
        }}
      />,
    );
    for (const s of ["Visit Summary", "Dr Omar Hassan", "Promo code", "Apple Pay", "STC Pay", "Confirm booking"]) {
      expect(html).toContain(s);
    }
    const err = new ApiClientError({
      code: "SLOT_CONFLICT",
      detail: "taken",
      status: 409,
      suggested_slots: [{ start_at: "2026-12-23T11:00:00+03:00" }],
    });
    expect(suggestedSlots(err)).toHaveLength(1);
  });
});

describe("SCR-014 visits + SCR-015 triage", () => {
  it("renders upcoming visit actions and classifies status", () => {
    const appt = {
      id: "a1", clinic_id: "c1", branch_id: "b1", department_id: null, patient_id: "p1",
      doctor_id: "d1", room_id: null, parent_appointment_id: null, appointment_number: "APT-1",
      visit_type: "Video" as const, status: "Scheduled" as const,
      scheduled_start_at: "2026-12-23T10:00:00+03:00", scheduled_end_at: "2026-12-23T10:20:00+03:00",
      buffer_end_at: "2026-12-23T10:25:00+03:00", payment_hold_expires_at: null, checked_in_at: null,
      checked_out_room_at: null, admitted_at: null, completed_at: null, cancelled_at: null,
      cancellation_reason: null, is_late_cancellation: false, no_show_marked_at: null,
      booking_channel: "PatientPortal" as const, patient_notes: null, cancellation_policy_preview: null,
    };
    const html = renderToString(<VisitsScreen initialAppointments={[appt]} />);
    for (const s of ["Upcoming", "Past", "Cancelled", "Check In", "Reschedule", "Cancel"]) {
      expect(html).toContain(s);
    }
    expect(isUpcoming({ ...appt, status: "Completed" })).toBe(false);
    expect(isUpcoming(appt)).toBe(true);
  });

  it("renders severity chips, vitals and flags red-flag vitals", () => {
    const html = renderToString(<TriageScreen appointmentId="a1" />);
    for (const s of ["Pre-Visit Triage", "Chief complaint", "Mild", "Critical", "Systolic BP", "Attach photo"]) {
      expect(html).toContain(s);
    }
    expect(SEVERITIES).toEqual(["Mild", "Moderate", "Severe", "Critical"]);
    expect(evaluateVitalsRedFlags({ ...EMPTY_VITALS_DRAFT, spo2_percent: "88" }, "Moderate").length).toBeGreaterThan(0);
    expect(evaluateVitalsRedFlags({ ...EMPTY_VITALS_DRAFT, spo2_percent: "98" }, "Moderate")).toEqual([]);
  });
});

describe("SCR-027 dependents", () => {
  it("renders self + dependent with Active/Switch and add sheet trigger", () => {
    const html = renderToString(
      <DependentsScreen
        initialDependents={[
          {
            id: "dep1", mrn: "MRN-2", first_name: "Lina", last_name: "Al-Mansour", full_name_ar: null,
            date_of_birth: "2018-05-01", biological_sex: "Female", guardian_patient_id: "p1",
            guardian_relationship: "Child", registered_clinic_id: "c1", blood_type: "O+",
            nationality_code: "SA", is_vat_exempt_citizen: true, national_id_type: null, national_id_masked: null,
            contact_email: null, contact_phone: null, address: null, emergency_contact_name: null,
            emergency_contact_phone: null, emergency_contact_relation: null, chronic_conditions: [],
            surgical_history: [], family_history: [], immunizations: [], preferred_pharmacy_name: null,
            preferred_pharmacy_id: null,
          },
        ]}
      />,
    );
    for (const s of ["Sara Al-Mansour", "Lina Al-Mansour", "Active", "Switch", "Add Family Member"]) {
      expect(html).toContain(s);
    }
  });
});

export interface CanonicalScreenSpec {
  id: string;
  title: string;
  workspace: string;
  milestone: 1 | 2 | 3 | 4;
  route: string;
}

export const CANONICAL_SCREENS: readonly CanonicalScreenSpec[] = [
  { id: "SCR-001", title: "Sign In & SSO", workspace: "Shared & Auth", milestone: 1, route: "/login" },
  { id: "SCR-002", title: "Sign Up, OTP & Optional MFA", workspace: "Shared & Auth", milestone: 1, route: "/signup" },
  { id: "SCR-003", title: "Password Reset", workspace: "Shared & Auth", milestone: 1, route: "/reset-password" },
  { id: "SCR-004", title: "Digital Consent Gate", workspace: "Shared & Auth", milestone: 1, route: "/consent-gate" },
  { id: "SCR-005", title: "Public eRx QR Verification Portal", workspace: "Shared & Auth", milestone: 3, route: "/verify-rx/[qrHash]" },
  { id: "SCR-006", title: "Guest / Multi-Party Consultation Join", workspace: "Shared & Auth", milestone: 2, route: "/guest-join/[token]" },
  { id: "SCR-007", title: "403 Forbidden & Clinician Break-Glass Prompt", workspace: "Shared & Auth", milestone: 1, route: "/forbidden" },
  { id: "SCR-008", title: "Account Settings, MFA, Sessions & Privacy/Export", workspace: "Shared & Auth", milestone: 1, route: "/account" },
  { id: "SCR-009", title: "Global Notification Center", workspace: "Shared & Auth", milestone: 4, route: "/notifications" },
  { id: "SCR-010", title: "Patient Dashboard", workspace: "Patient Portal", milestone: 1, route: "/patient" },
  { id: "SCR-011", title: "Doctor Discovery & Search", workspace: "Patient Portal", milestone: 1, route: "/patient/doctors" },
  { id: "SCR-012", title: "Doctor Profile & Local-TZ Slot Picker", workspace: "Patient Portal", milestone: 1, route: "/patient/doctors/[doctorId]" },
  { id: "SCR-013", title: "Booking Checkout & Payment", workspace: "Patient Portal", milestone: 1, route: "/patient/checkout" },
  { id: "SCR-014", title: "My Appointments & Cancel/Reschedule Policy", workspace: "Patient Portal", milestone: 1, route: "/patient/appointments" },
  { id: "SCR-015", title: "Pre-Visit Triage & Device Check", workspace: "Patient Portal", milestone: 2, route: "/patient/appointments/[id]/triage" },
  { id: "SCR-016", title: "Virtual Waiting Room", workspace: "Patient Portal", milestone: 2, route: "/patient/appointments/[id]/waiting-room" },
  { id: "SCR-017", title: "Live Video Consultation Room — Patient", workspace: "Patient Portal", milestone: 2, route: "/patient/video/[sessionId]" },
  { id: "SCR-018", title: "Async E-Visit Submission & Thread", workspace: "Patient Portal", milestone: 2, route: "/patient/async-visits" },
  { id: "SCR-019", title: "Post-Visit Follow-Up Chat & Review", workspace: "Patient Portal", milestone: 3, route: "/patient/follow-up/[encounterId]" },
  { id: "SCR-020", title: "Longitudinal EHR Timeline", workspace: "Patient Portal", milestone: 3, route: "/patient/records/timeline" },
  { id: "SCR-021", title: "CarePlan, Medication Reminders & Handouts", workspace: "Patient Portal", milestone: 3, route: "/patient/records/care-plans" },
  { id: "SCR-022", title: "E-Prescriptions & Signed PDF/QR Viewer", workspace: "Patient Portal", milestone: 3, route: "/patient/records/prescriptions" },
  { id: "SCR-023", title: "Lab Orders, Results & External PDF Upload", workspace: "Patient Portal", milestone: 3, route: "/patient/records/labs" },
  { id: "SCR-024", title: "Billing, Invoices & VAT Receipts", workspace: "Patient Portal", milestone: 4, route: "/patient/billing/invoices" },
  { id: "SCR-025", title: "Insurance Policies, Saved Cards & Subscriptions", workspace: "Patient Portal", milestone: 4, route: "/patient/billing/methods" },
  { id: "SCR-026", title: "Health Profile & Medical Baseline", workspace: "Patient Portal", milestone: 1, route: "/patient/profile" },
  { id: "SCR-027", title: "Family & Dependent Profiles", workspace: "Patient Portal", milestone: 1, route: "/patient/dependents" },
  { id: "SCR-028", title: "Doctor Dashboard & Daily Queue", workspace: "Doctor Console", milestone: 1, route: "/doctor" },
  { id: "SCR-029", title: "Schedule Templates & Overrides", workspace: "Doctor Console", milestone: 1, route: "/doctor/schedule" },
  { id: "SCR-030", title: "Waiting Room Queue & Admit Drawer", workspace: "Doctor Console", milestone: 2, route: "/doctor/waiting-room" },
  { id: "SCR-031", title: "Live Consultation Split-Workspace", workspace: "Doctor Console", milestone: 2, route: "/doctor/video/[sessionId]" },
  { id: "SCR-032", title: "ClinicalNote Sign-Off & NoteAmendment", workspace: "Doctor Console", milestone: 3, route: "/doctor/notes/[noteId]" },
  { id: "SCR-033", title: "E-Prescription Authoring & Safety Modal", workspace: "Doctor Console", milestone: 3, route: "/doctor/prescriptions" },
  { id: "SCR-034", title: "LabOrder Placement & LabResult Review", workspace: "Doctor Console", milestone: 3, route: "/doctor/labs" },
  { id: "SCR-035", title: "Async E-Visit Review Queue", workspace: "Doctor Console", milestone: 2, route: "/doctor/async-visits" },
  { id: "SCR-036", title: "CarePlan & Specialist Referral Drawer", workspace: "Doctor Console", milestone: 3, route: "/doctor/care-plans" },
  { id: "SCR-037", title: "Patient Directory — ReBAC-Scoped", workspace: "Doctor Console", milestone: 1, route: "/doctor/patients" },
  { id: "SCR-037B", title: "Patient Longitudinal Chart (Doctor EHR)", workspace: "Doctor Console", milestone: 3, route: "/doctor/patients/[patientId]/chart" },
  { id: "SCR-038", title: "Post-Visit Follow-Up Chat Inbox", workspace: "Doctor Console", milestone: 3, route: "/doctor/follow-up" },
  { id: "SCR-039", title: "Consultation Activity & Payout Statements", workspace: "Doctor Console", milestone: 4, route: "/doctor/payouts" },
  { id: "SCR-040", title: "Doctor Profile, License & Credentials", workspace: "Doctor Console", milestone: 1, route: "/doctor/credentials" },
  { id: "SCR-041", title: "Nurse Triage & Waiting Room Readiness Board", workspace: "Nurse Workspace", milestone: 2, route: "/nurse" },
  { id: "SCR-042", title: "TriageIntake & Vitals Editor", workspace: "Nurse Workspace", milestone: 2, route: "/nurse/triage/[appointmentId]" },
  { id: "SCR-043", title: "CarePlan Follow-Up Tasks", workspace: "Nurse Workspace", milestone: 3, route: "/nurse/care-tasks" },
  { id: "SCR-044", title: "Multi-Doctor Master Calendar", workspace: "Receptionist Workspace", milestone: 1, route: "/reception" },
  { id: "SCR-045", title: "Phone / Walk-In Assisted Booking", workspace: "Receptionist Workspace", milestone: 1, route: "/reception/book" },
  { id: "SCR-046", title: "In-Clinic Check-In & Room Board", workspace: "Receptionist Workspace", milestone: 2, route: "/reception/rooms" },
  { id: "SCR-047", title: "Waitlist & Cancellation Manager", workspace: "Receptionist Workspace", milestone: 1, route: "/reception/waitlist" },
  { id: "SCR-048", title: "Quick Patient Registration", workspace: "Receptionist Workspace", milestone: 1, route: "/reception/register-patient" },
  { id: "SCR-049", title: "Invoices & Payment Ledger", workspace: "Billing Workspace", milestone: 4, route: "/billing" },
  { id: "SCR-050", title: "Payment Failure, Refund & Void Drawer", workspace: "Billing Workspace", milestone: 4, route: "/billing/refunds" },
  { id: "SCR-051", title: "InsurancePolicy & Eligibility Verification", workspace: "Billing Workspace", milestone: 4, route: "/billing/eligibility" },
  { id: "SCR-052", title: "InsuranceClaim Queue — CPT/ICD-10", workspace: "Billing Workspace", milestone: 4, route: "/billing/claims" },
  { id: "SCR-053", title: "Financial Reports, VAT & Consultant Payouts", workspace: "Billing Workspace", milestone: 4, route: "/billing/reports" },
  { id: "SCR-054", title: "ServicePricing & SubscriptionPlans", workspace: "Billing Workspace", milestone: 4, route: "/billing/pricing" },
  { id: "SCR-055", title: "Clinic Operations & KPI Dashboard", workspace: "Admin Governance", milestone: 4, route: "/admin" },
  { id: "SCR-056", title: "Multi-Clinic, Branch, Dept & Room Setup", workspace: "Admin Governance", milestone: 1, route: "/admin/organization" },
  { id: "SCR-057", title: "Doctor Verification & License Expiry Queue", workspace: "Admin Governance", milestone: 1, route: "/admin/doctor-verification" },
  { id: "SCR-058", title: "StaffMember & RBAC/ReBAC Role Management", workspace: "Admin Governance", milestone: 1, route: "/admin/staff" },
  { id: "SCR-059", title: "FormularyDrug & Clinical Templates Manager", workspace: "Admin Governance", milestone: 3, route: "/admin/catalog" },
  { id: "SCR-060", title: "Immutable PHI AuditLog Explorer", workspace: "Admin Governance", milestone: 4, route: "/admin/audit-logs" },
  { id: "SCR-061", title: "Break-Glass Emergency Review Queue", workspace: "Admin Governance", milestone: 4, route: "/admin/break-glass" },
  { id: "SCR-062", title: "System Settings & Compliance Policies", workspace: "Admin Governance", milestone: 1, route: "/admin/settings" },
] as const;

export function getScreenSpec(id: string): CanonicalScreenSpec {
  const found = CANONICAL_SCREENS.find((s) => s.id === id);
  if (!found) throw new Error(`Unknown canonical screen id: ${id}`);
  return found;
}

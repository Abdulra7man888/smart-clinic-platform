"use client";

import React, { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StatusBadge, TextField } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import type { BranchDto, PatientSummaryDto, RoomDto } from "@/features/identity-tenancy/types";
import {
  formatLocalDateTime,
  newIdempotencyKey,
  SlotPicker,
  type AppointmentCheckoutResponseDto,
  type AvailableSlotDto,
  type DoctorDiscoveryCardDto,
  type PaymentDto,
  type VisitType,
} from "@/features/scheduling";

export default function ReceptionAssistedBookPage() {
  const { user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const [branches, setBranches] = useState<BranchDto[]>([]);
  const [doctors, setDoctors] = useState<DoctorDiscoveryCardDto[]>([]);
  const [rooms, setRooms] = useState<RoomDto[]>([]);
  const [patients, setPatients] = useState<PatientSummaryDto[]>([]);
  const [patientQuery, setPatientQuery] = useState("");

  const [selectedPatientId, setSelectedPatientId] = useState("");
  const [branchId, setBranchId] = useState("");
  const [doctorId, setDoctorId] = useState("");
  const [visitType, setVisitType] = useState<VisitType>("InPerson");
  const [bookingChannel, setBookingChannel] = useState<"ReceptionistPhone" | "WalkIn">("WalkIn");
  const [roomId, setRoomId] = useState("");
  const [selectedSlot, setSelectedSlot] = useState<AvailableSlotDto | null>(null);
  const [notes, setNotes] = useState("");

  const [result, setResult] = useState<AppointmentCheckoutResponseDto | null>(null);
  const [paid, setPaid] = useState<PaymentDto | null>(null);
  const [suggestedSlots, setSuggestedSlots] = useState<AvailableSlotDto[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadSetup = useCallback(async () => {
    if (!user || !activeClinicId) return;
    try {
      const ctx = headersCtx();
      const [bRes, dRes] = await Promise.all([
        apiRequest<{ data: BranchDto[] }>(`/discovery/branches?clinic_id=${activeClinicId}`, {
          ctx,
          onTokenRefreshed: applyAuthResponse,
        }),
        apiRequest<{ data: DoctorDiscoveryCardDto[] }>("/discovery/doctors?limit=50", {
          ctx,
          onTokenRefreshed: applyAuthResponse,
        }),
      ]);
      setBranches(bRes.data.data);
      setDoctors(dRes.data.data);
      if (bRes.data.data.length > 0) setBranchId((p) => p || bRes.data.data[0].id);
      if (dRes.data.data.length > 0) setDoctorId((p) => p || dRes.data.data[0].id);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load booking options");
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) void loadSetup();
  }, [activeClinicId, isHydrating, loadSetup, user]);

  useEffect(() => {
    if (!user || !activeClinicId || !branchId) return;
    apiRequest<{ data: RoomDto[] }>(`/rooms?branch_id=${branchId}`, {
      ctx: headersCtx(),
      onTokenRefreshed: applyAuthResponse,
    })
      .then((res) => setRooms(res.data.data))
      .catch(() => setRooms([]));
  }, [activeClinicId, applyAuthResponse, branchId, headersCtx, user]);

  const handleSearchPatients = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const params = new URLSearchParams({ limit: "20" });
      if (patientQuery.trim()) params.set("q", patientQuery.trim());
      const res = await apiRequest<{ data: PatientSummaryDto[] }>(
        `/patients/search?${params.toString()}`,
        { ctx: headersCtx(), onTokenRefreshed: applyAuthResponse },
      );
      setPatients(res.data.data);
      if (res.data.data.length > 0 && !selectedPatientId) {
        setSelectedPatientId(res.data.data[0].id);
      }
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Patient search failed");
    } finally {
      setBusy(false);
    }
  };

  const handleBook = async (overrideStartAt?: string) => {
    const slotStart = overrideStartAt ?? selectedSlot?.start_at;
    if (!activeClinicId || !branchId || !doctorId || !selectedPatientId || !slotStart) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    setSuggestedSlots([]);
    try {
      const res = await apiRequest<AppointmentCheckoutResponseDto>("/appointments/assisted-book", {
        method: "POST",
        body: {
          clinic_id: activeClinicId,
          branch_id: branchId,
          doctor_id: doctorId,
          patient_id: selectedPatientId,
          visit_type: visitType,
          booking_channel: bookingChannel,
          scheduled_start_at: slotStart,
          room_id: visitType === "InPerson" && roomId ? roomId : null,
          patient_notes: notes.trim() || null,
        },
        ctx: headersCtx({ idempotencyKey: newIdempotencyKey("ast") }),
        onTokenRefreshed: applyAuthResponse,
      });
      setResult(res.data);
      setPaid(null);
      setNotice(`Assisted booking ${res.data.appointment.appointment_number} created! Capture desk payment below to confirm.`);
    } catch (err) {
      if (err instanceof ApiClientError) {
        setError(err.problem.detail);
        if (err.problem.code === "SLOT_CONFLICT") {
          setSuggestedSlots((err.problem.suggested_slots as unknown as AvailableSlotDto[]) ?? []);
        }
      } else {
        setError("Assisted booking failed");
      }
    } finally {
      setBusy(false);
    }
  };

  const handleCollectDeskPayment = async (method: "Cash" | "Mada") => {
    if (!result) return;
    setBusy(true);
    setError(null);
    try {
      const res = await apiRequest<PaymentDto>(`/invoices/${result.invoice.id}/payments`, {
        method: "POST",
        body: {
          payment_type: "Capture",
          payment_method: method,
          amount: result.invoice.patient_responsibility_amount,
        },
        ctx: headersCtx({ idempotencyKey: newIdempotencyKey("deskpay") }),
        onTokenRefreshed: applyAuthResponse,
      });
      setPaid(res.data);
      setNotice(`Desk ${method} payment captured — appointment confirmed as Scheduled.`);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Payment capture failed");
    } finally {
      setBusy(false);
    }
  };

  return (
    <AppShell title={t("scr.045.title")} screenId="SCR-045">
      <WorkspaceGuard requireClinic>
        <div style={{ display: "grid", gap: "1.25rem" }}>
          {error && <Banner tone="critical">{error}</Banner>}
          {notice && <Banner tone="success">{notice}</Banner>}

          <Card title="1. Select Patient" subtitle="Search existing clinic patients or register a new walk-in patient first.">
            <form onSubmit={handleSearchPatients} style={{ display: "flex", gap: "0.6rem", alignItems: "end", flexWrap: "wrap" }}>
              <div style={{ flex: "1 1 240px" }}>
                <TextField label="Patient Name or MRN" value={patientQuery} onChange={(e) => setPatientQuery(e.target.value)} placeholder="Search by name / MRN" />
              </div>
              <Button type="submit" variant="tonal" disabled={busy}>
                Search Patients
              </Button>
              <Link href="/reception/register-patient">
                <Button type="button" variant="outlined">Register Walk-In</Button>
              </Link>
            </form>

            {patients.length > 0 && (
              <div style={{ marginTop: "0.75rem" }}>
                <select
                  className="m3-input"
                  value={selectedPatientId}
                  onChange={(e) => setSelectedPatientId(e.target.value)}
                >
                  {patients.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.first_name} {p.last_name} ({p.mrn})
                    </option>
                  ))}
                </select>
              </div>
            )}
          </Card>

          <Card title="2. Choose Branch, Doctor, Channel & Slot">
            <div style={{ display: "grid", gap: "0.85rem" }}>
              <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(180px, 1fr))", gap: "0.75rem" }}>
                <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
                  <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Branch</span>
                  <select className="m3-input" value={branchId} onChange={(e) => setBranchId(e.target.value)}>
                    {branches.map((b) => (
                      <option key={b.id} value={b.id}>
                        {b.name}
                      </option>
                    ))}
                  </select>
                </label>

                <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
                  <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Doctor</span>
                  <select className="m3-input" value={doctorId} onChange={(e) => setDoctorId(e.target.value)}>
                    {doctors.map((d) => (
                      <option key={d.id} value={d.id}>
                        Dr. {d.full_name}
                      </option>
                    ))}
                  </select>
                </label>

                <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
                  <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Visit Type</span>
                  <select className="m3-input" value={visitType} onChange={(e) => setVisitType(e.target.value as VisitType)}>
                    <option value="InPerson">In-Person</option>
                    <option value="Video">Video</option>
                    <option value="AudioOnly">Audio Only</option>
                  </select>
                </label>

                <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
                  <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Booking Channel</span>
                  <select
                    className="m3-input"
                    value={bookingChannel}
                    onChange={(e) => setBookingChannel(e.target.value as "ReceptionistPhone" | "WalkIn")}
                  >
                    <option value="WalkIn">Walk-In</option>
                    <option value="ReceptionistPhone">Receptionist Phone</option>
                  </select>
                </label>

                {visitType === "InPerson" && (
                  <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
                    <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Physical Room (Optional)</span>
                    <select className="m3-input" value={roomId} onChange={(e) => setRoomId(e.target.value)}>
                      <option value="">Assign at Check-In</option>
                      {rooms.map((r) => (
                        <option key={r.id} value={r.id}>
                          Room {r.room_number} — {r.name} ({r.operational_status})
                        </option>
                      ))}
                    </select>
                  </label>
                )}
              </div>

              {doctorId && branchId && (
                <SlotPicker
                  doctorId={doctorId}
                  branchId={branchId}
                  visitType={visitType}
                  selectedStartAt={selectedSlot?.start_at ?? null}
                  onSelect={setSelectedSlot}
                />
              )}

              <TextField label="Reception Notes (Optional)" value={notes} onChange={(e) => setNotes(e.target.value)} />

              <div>
                <Button disabled={busy || !selectedPatientId || !selectedSlot} onClick={() => void handleBook()}>
                  {busy ? "Creating Booking..." : "Lock Slot & Create Assisted Booking"}
                </Button>
              </div>
            </div>
          </Card>

          {suggestedSlots.length > 0 && (
            <Card title="Slot Conflict — Suggested Alternatives">
              <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap" }}>
                {suggestedSlots.map((s) => (
                  <Button key={s.start_at} variant="tonal" disabled={busy} onClick={() => void handleBook(s.start_at)}>
                    {formatLocalDateTime(s.start_at)}
                  </Button>
                ))}
              </div>
            </Card>
          )}

          {result && (
            <Card title={`Invoice ${result.invoice.invoice_number} — ${result.invoice.total_amount.toFixed(2)} ${result.invoice.currency}`}>
              <div style={{ display: "flex", gap: "0.75rem", alignItems: "center", flexWrap: "wrap" }}>
                <StatusBadge label={result.appointment.appointment_number} />
                <StatusBadge label={paid ? "Scheduled (Paid)" : result.appointment.status} tone={paid ? "success" : "warning"} />
                {!paid && (
                  <>
                    <Button disabled={busy} onClick={() => void handleCollectDeskPayment("Cash")}>
                      Collect Cash &amp; Confirm
                    </Button>
                    <Button variant="tonal" disabled={busy} onClick={() => void handleCollectDeskPayment("Mada")}>
                      Collect Mada POS &amp; Confirm
                    </Button>
                  </>
                )}
              </div>
            </Card>
          )}
        </div>
      </WorkspaceGuard>
    </AppShell>
  );
}

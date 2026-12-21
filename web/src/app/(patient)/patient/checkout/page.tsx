"use client";

import React, { Suspense, useEffect, useState } from "react";
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge, TextField } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import {
  formatLocalDateTime,
  newIdempotencyKey,
  WaitlistSheet,
  type AppointmentCheckoutResponseDto,
  type AvailableSlotDto,
  type PaymentDto,
  type ValidatePromoCodeResponseDto,
  type VisitType,
} from "@/features/scheduling";

function CheckoutContent() {
  const search = useSearchParams();
  const { headersCtx, applyAuthResponse } = useAuth();

  const clinicId = search.get("clinicId") ?? "";
  const branchId = search.get("branchId") ?? "";
  const departmentId = search.get("departmentId") || null;
  const doctorId = search.get("doctorId") ?? "";
  const doctorName = search.get("doctorName") ?? "Selected Doctor";
  const branchName = search.get("branchName") ?? "Selected Branch";
  const visitType = (search.get("visitType") as VisitType) || "Video";
  const [startAt, setStartAt] = useState(search.get("startAt") ?? "");

  const [patientNotes, setPatientNotes] = useState("");
  const [promoCode, setPromoCode] = useState("");
  const [promoPreview, setPromoPreview] = useState<ValidatePromoCodeResponseDto | null>(null);
  const [paymentMethod, setPaymentMethod] = useState("Mada");
  const [checkoutRes, setCheckoutRes] = useState<AppointmentCheckoutResponseDto | null>(null);
  const [capturedPayment, setCapturedPayment] = useState<PaymentDto | null>(null);
  const [suggestedSlots, setSuggestedSlots] = useState<AvailableSlotDto[]>([]);
  const [waitlistEligible, setWaitlistEligible] = useState(false);
  const [holdSecondsLeft, setHoldSecondsLeft] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    if (!checkoutRes?.appointment.payment_hold_expires_at || capturedPayment) {
      setHoldSecondsLeft(null);
      return;
    }
    const targetMs = new Date(checkoutRes.appointment.payment_hold_expires_at).getTime();
    const tick = () => {
      const diff = Math.max(0, Math.floor((targetMs - Date.now()) / 1000));
      setHoldSecondsLeft(diff);
    };
    tick();
    const timer = setInterval(tick, 1000);
    return () => clearInterval(timer);
  }, [checkoutRes, capturedPayment]);

  const handleValidatePromo = async () => {
    if (!clinicId || !promoCode.trim()) return;
    setBusy(true);
    setError(null);
    try {
      const res = await apiRequest<ValidatePromoCodeResponseDto>("/promo-codes/validate", {
        method: "POST",
        body: { clinic_id: clinicId, code: promoCode.trim(), subtotal_amount: 250 },
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setPromoPreview(res.data);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Promo validation failed");
    } finally {
      setBusy(false);
    }
  };

  const handleLockSlot = async (overrideStartAt?: string) => {
    const slotStart = overrideStartAt ?? startAt;
    if (!clinicId || !branchId || !doctorId || !slotStart) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    setSuggestedSlots([]);
    setWaitlistEligible(false);
    try {
      const res = await apiRequest<AppointmentCheckoutResponseDto>("/appointments/checkout", {
        method: "POST",
        body: {
          clinic_id: clinicId,
          branch_id: branchId,
          department_id: departmentId,
          doctor_id: doctorId,
          visit_type: visitType,
          scheduled_start_at: slotStart,
          promo_code: promoCode.trim() || null,
          patient_notes: patientNotes.trim() || null,
        },
        ctx: headersCtx({ idempotencyKey: newIdempotencyKey("chk") }),
        onTokenRefreshed: applyAuthResponse,
      });
      setStartAt(slotStart);
      setCheckoutRes(res.data);
      setNotice("Slot locked for 15 minutes! Complete payment below to confirm your appointment.");
    } catch (err) {
      if (err instanceof ApiClientError) {
        setError(err.problem.detail);
        if (err.problem.code === "SLOT_CONFLICT") {
          setSuggestedSlots((err.problem.suggested_slots as unknown as AvailableSlotDto[]) ?? []);
          setWaitlistEligible(Boolean(err.problem.waitlist_eligible));
        }
      } else {
        setError("Failed to reserve slot");
      }
    } finally {
      setBusy(false);
    }
  };

  const handlePayNow = async () => {
    if (!checkoutRes) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await apiRequest<PaymentDto>(`/invoices/${checkoutRes.invoice.id}/payments`, {
        method: "POST",
        body: {
          payment_type: "Capture",
          payment_method: paymentMethod,
          gateway_source_token: "tok_mock_valid",
          amount: checkoutRes.invoice.patient_responsibility_amount,
        },
        ctx: headersCtx({ idempotencyKey: newIdempotencyKey("pay") }),
        onTokenRefreshed: applyAuthResponse,
      });
      setCapturedPayment(res.data);
      setNotice("Payment captured! Your appointment is now Scheduled.");
    } catch (err) {
      if (err instanceof ApiClientError && err.problem.code === "HOLD_EXPIRED") {
        setError("Your 15-minute payment hold expired and the slot was released. Please choose a fresh slot.");
        setCheckoutRes(null);
      } else {
        setError(err instanceof ApiClientError ? err.problem.detail : "Payment capture failed");
      }
    } finally {
      setBusy(false);
    }
  };

  if (!clinicId || !branchId || !doctorId || !startAt) {
    return (
      <StateView
        state="empty"
        title="No appointment slot selected"
        description="Browse verified doctors and choose an available slot to begin checkout."
        action={
          <Link href="/patient/doctors">
            <Button>Find a Doctor</Button>
          </Link>
        }
      />
    );
  }

  const holdMinutes = holdSecondsLeft != null ? Math.floor(holdSecondsLeft / 60) : 0;
  const holdRemSecs = holdSecondsLeft != null ? holdSecondsLeft % 60 : 0;

  return (
    <div style={{ display: "grid", gap: "1.25rem" }}>
      {error && <Banner tone="critical">{error}</Banner>}
      {notice && <Banner tone="success">{notice}</Banner>}

      <Card title="Appointment Summary" subtitle={`${branchName} · ${visitType}`}>
        <div style={{ display: "grid", gap: "0.4rem", fontSize: "0.95rem" }}>
          <div><strong>Clinician:</strong> Dr. {doctorName}</div>
          <div><strong>Scheduled Time:</strong> {formatLocalDateTime(startAt)}</div>
          {checkoutRes && (
            <div style={{ display: "flex", gap: "0.5rem", alignItems: "center", flexWrap: "wrap", marginTop: "0.35rem" }}>
              <StatusBadge label={checkoutRes.appointment.appointment_number} />
              <StatusBadge
                label={capturedPayment ? "Scheduled" : checkoutRes.appointment.status}
                tone={capturedPayment ? "success" : "warning"}
              />
              {holdSecondsLeft !== null && !capturedPayment && (
                <StatusBadge
                  label={
                    holdSecondsLeft > 0
                      ? `Hold expires in ${holdMinutes}:${String(holdRemSecs).padStart(2, "0")}`
                      : "Hold Expired"
                  }
                  tone={holdSecondsLeft > 120 ? "warning" : "critical"}
                />
              )}
            </div>
          )}
        </div>
      </Card>

      {!checkoutRes && (
        <Card title="Step 1: Lock Slot & Generate Invoice" subtitle="Protected by PostgreSQL GiST exclusion constraints to prevent double booking.">
          <div style={{ display: "grid", gap: "0.85rem" }}>
            <TextField
              label="Notes for the Doctor (Optional)"
              placeholder="Briefly describe your reason for visit"
              value={patientNotes}
              onChange={(e) => setPatientNotes(e.target.value)}
            />
            <div style={{ display: "flex", gap: "0.5rem", alignItems: "end", flexWrap: "wrap" }}>
              <div style={{ flex: "1 1 220px" }}>
                <TextField
                  label="Promo Code (Optional)"
                  placeholder="WELCOME10"
                  value={promoCode}
                  onChange={(e) => setPromoCode(e.target.value)}
                />
              </div>
              <Button type="button" variant="tonal" disabled={busy || !promoCode.trim()} onClick={handleValidatePromo}>
                Apply Promo
              </Button>
            </div>
            {promoPreview && (
              <Banner tone={promoPreview.valid ? "success" : "warning"}>
                {promoPreview.valid
                  ? `Promo applied! Estimated discount: ${promoPreview.discount_amount.toFixed(2)} SAR`
                  : promoPreview.reason ?? "Invalid promo code"}
              </Banner>
            )}
            <div>
              <Button disabled={busy} onClick={() => void handleLockSlot()}>
                {busy ? "Reserving Slot..." : "Reserve Slot (15-Min Hold) & Proceed to Payment"}
              </Button>
            </div>
          </div>
        </Card>
      )}

      {suggestedSlots.length > 0 && (
        <Card title="Slot Just Taken — Suggested Alternatives" subtitle="Pick an immediate next open slot below to re-lock atomically.">
          <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap" }}>
            {suggestedSlots.map((slot) => (
              <Button key={slot.start_at} variant="tonal" disabled={busy} onClick={() => void handleLockSlot(slot.start_at)}>
                {formatLocalDateTime(slot.start_at)}
              </Button>
            ))}
          </div>
        </Card>
      )}

      {waitlistEligible && (
        <Card title="Or Join Waitlist for This Doctor">
          <WaitlistSheet clinicId={clinicId} branchId={branchId} doctorId={doctorId} defaultVisitType={visitType} />
        </Card>
      )}

      {checkoutRes && !capturedPayment && (
        <Card title={`Step 2: Complete Payment — ${checkoutRes.invoice.invoice_number}`} subtitle="ZATCA-compliant itemized VAT breakdown (0% citizen healthcare exemption applied automatically).">
          <div style={{ display: "grid", gap: "0.85rem" }}>
            <div style={{ display: "grid", gap: "0.35rem", fontSize: "0.9rem" }}>
              {checkoutRes.invoice.items.map((item) => (
                <div key={item.id} style={{ display: "flex", justifyContent: "space-between" }}>
                  <span>{item.description}</span>
                  <strong>{item.line_total.toFixed(2)} {checkoutRes.invoice.currency}</strong>
                </div>
              ))}
              <hr style={{ border: "none", borderTop: "1px solid var(--m3-outline-variant)", margin: "0.35rem 0" }} />
              <div style={{ display: "flex", justifyContent: "space-between" }}>
                <span>Subtotal</span>
                <span>{checkoutRes.invoice.subtotal_amount.toFixed(2)} {checkoutRes.invoice.currency}</span>
              </div>
              {checkoutRes.invoice.discount_amount > 0 && (
                <div style={{ display: "flex", justifyContent: "space-between" }}>
                  <span>Discount</span>
                  <span>-{checkoutRes.invoice.discount_amount.toFixed(2)} {checkoutRes.invoice.currency}</span>
                </div>
              )}
              <div style={{ display: "flex", justifyContent: "space-between" }}>
                <span>VAT ({checkoutRes.invoice.vat_rate_applied ?? 0}%)</span>
                <span>{checkoutRes.invoice.vat_amount.toFixed(2)} {checkoutRes.invoice.currency}</span>
              </div>
              <div style={{ display: "flex", justifyContent: "space-between", fontSize: "1.05rem" }}>
                <strong>Total Due</strong>
                <strong>{checkoutRes.invoice.patient_responsibility_amount.toFixed(2)} {checkoutRes.invoice.currency}</strong>
              </div>
            </div>

            <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem", maxWidth: 280 }}>
              <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Payment Method</span>
              <select className="m3-input" value={paymentMethod} onChange={(e) => setPaymentMethod(e.target.value)}>
                <option value="Mada">Mada</option>
                <option value="Card">Credit / Debit Card</option>
                <option value="ApplePay">Apple Pay</option>
                <option value="STCPay">STC Pay</option>
              </select>
            </label>

            <div>
              <Button disabled={busy || holdSecondsLeft === 0} onClick={() => void handlePayNow()}>
                {busy
                  ? "Capturing Payment..."
                  : `Pay ${checkoutRes.invoice.patient_responsibility_amount.toFixed(2)} ${checkoutRes.invoice.currency} & Confirm`}
              </Button>
            </div>
          </div>
        </Card>
      )}

      {capturedPayment && (
        <Card title="Booking Confirmed!">
          <div style={{ display: "grid", gap: "0.65rem" }}>
            <p style={{ margin: 0 }}>
              Payment reference <strong>{capturedPayment.gateway_transaction_id ?? capturedPayment.id}</strong> captured ({capturedPayment.amount.toFixed(2)} {capturedPayment.currency}).
            </p>
            <div>
              <Link href="/patient/appointments">
                <Button>View My Appointments</Button>
              </Link>
            </div>
          </div>
        </Card>
      )}
    </div>
  );
}

export default function PatientCheckoutPage() {
  const { t } = useI18n();
  return (
    <AppShell title={t("scr.013.title")} screenId="SCR-013">
      <WorkspaceGuard>
        <Suspense fallback={<StateView state="loading" title={t("common.loading")} />}>
          <CheckoutContent />
        </Suspense>
      </WorkspaceGuard>
    </AppShell>
  );
}

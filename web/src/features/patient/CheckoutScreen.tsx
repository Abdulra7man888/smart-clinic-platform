"use client";
/** SCR-013 Booking Checkout & Payment (Figma 67:2605 / 66:2697). */
import { useEffect, useMemo, useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import {
  M3Button, M3Card, M3Chip, M3Radio, M3StateView, M3TextField,
} from "@/components/m3";
import { ApiClientError, apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { errorMessage } from "@/features/auth/auth-api";
import {
  formatLocalDateTime, newIdempotencyKey,
  type AppointmentCheckoutResponseDto, type AvailableSlotDto, type PaymentDto,
  type ValidatePromoCodeResponseDto,
} from "@/features/scheduling/types";
import { slotStart } from "@/features/scheduling/SlotPicker";
import { L, money, pickNum, pickStr, rec } from "./patient-shared";

const METHODS = ["Card", "Mada", "ApplePay", "STCPay"] as const;
export type PaymentMethod = (typeof METHODS)[number];
export function suggestedSlots(err: unknown): AvailableSlotDto[] {
  if (err instanceof ApiClientError) {
    const s = rec(err.problem).suggested_slots;
    if (Array.isArray(s)) return s as AvailableSlotDto[];
  }
  return [];
}
export function CheckoutScreen({ params: paramsProp }: {
  params?: Record<string, string>;
}) {
  const auth = useAuth(); const { locale } = useI18n(); const router = useRouter();
  const search = useSearchParams();
  const params = useMemo(() => paramsProp ?? Object.fromEntries(search.entries()),
    [paramsProp, search]);
  const [promo, setPromo] = useState(""); const [notes, setNotes] = useState("");
  const [promoResult, setPromoResult] = useState<ValidatePromoCodeResponseDto | null>(null);
  const [checkout, setCheckout] = useState<AppointmentCheckoutResponseDto | null>(null);
  const [method, setMethod] = useState<PaymentMethod>("Card");
  const [busy, setBusy] = useState(false); const [error, setError] = useState<string | null>(null);
  const [conflict, setConflict] = useState<AvailableSlotDto[] | null>(null);
  const [holdExpired, setHoldExpired] = useState(false);
  const [paid, setPaid] = useState(false);
  const [startAt, setStartAt] = useState(params.startAt ?? "");
  const [endAt, setEndAt] = useState(params.endAt ?? "");
  const [holdLeft, setHoldLeft] = useState<number | null>(null);
  const holdExpiresAt = checkout?.appointment?.payment_hold_expires_at ?? null;
  useEffect(() => {
    if (!holdExpiresAt) return;
    const tick = () => setHoldLeft(Math.max(0,
      Math.floor((new Date(holdExpiresAt).getTime() - Date.now()) / 1000)));
    tick(); const t = setInterval(tick, 1000); return () => clearInterval(t);
  }, [holdExpiresAt]);
  const subtotal = Number(params.fee ?? 0) || undefined;
  const discount = promoResult?.discount_amount;
  const total = checkout?.invoice?.total_amount
    ?? pickNum(checkout?.invoice, ["total", "amount_due"])
    ?? (subtotal !== undefined ? Math.max(0, subtotal - (discount ?? 0)) : undefined);
  async function validatePromo() {
    if (!promo.trim()) return;
    setBusy(true); setError(null);
    try {
      const { data } = await apiRequest<ValidatePromoCodeResponseDto>(
        "/promo-codes/validate", { method: "POST", ctx: auth.headersCtx(),
          onTokenRefreshed: auth.applyAuthResponse,
          body: { clinic_id: params.clinicId, code: promo.trim(),
            subtotal_amount: subtotal ?? 0 } });
      setPromoResult(data);
      if (data.valid === false) setError(data.reason ??
        L(locale, "Promo code is not valid.", "رمز الخصم غير صالح."));
    } catch (e) { setError(errorMessage(e, locale)); }
    finally { setBusy(false); }
  }
  async function createHold() {
    setBusy(true); setError(null); setConflict(null); setHoldExpired(false);
    try {
      const { data } = await apiRequest<AppointmentCheckoutResponseDto>(
        "/appointments/checkout", {
          method: "POST",
          ctx: auth.headersCtx({ idempotencyKey: newIdempotencyKey("appt") }),
          body: { clinic_id: params.clinicId, branch_id: params.branchId,
            department_id: params.departmentId || null, doctor_id: params.doctorId,
            visit_type: params.visitType, scheduled_start_at: startAt,
            scheduled_end_at: endAt, promo_code: promo.trim() || null,
            patient_notes: notes || null },
        });
      setCheckout(data);
    } catch (e) {
      if (e instanceof ApiClientError &&
          (e.problem.status === 409 || e.problem.code === "SLOT_CONFLICT")) {
        setConflict(suggestedSlots(e));
      } else setError(errorMessage(e, locale));
    } finally { setBusy(false); }
  }
  async function pay() {
    const invoiceId = checkout?.invoice?.id;
    if (!invoiceId) { setError(L(locale, "No invoice to pay yet.", "لا فاتورة للدفع بعد.")); return; }
    setBusy(true); setError(null);
    try {
      await apiRequest<PaymentDto>(`/invoices/${invoiceId}/payments`, {
        method: "POST",
        ctx: auth.headersCtx({ idempotencyKey: newIdempotencyKey("pay") }),
        onTokenRefreshed: auth.applyAuthResponse,
        body: {
          payment_method: method,
          amount: checkout?.invoice?.patient_responsibility_amount ?? total ?? 0,
        },
      });
      setPaid(true);
    } catch (e) {
      if (e instanceof ApiClientError &&
          (e.problem.status === 422 || e.problem.code === "HOLD_EXPIRED")) {
        setHoldExpired(true); setCheckout(null);
      } else setError(errorMessage(e, locale));
    } finally { setBusy(false); }
  }
  if (paid) return (
    <M3StateView variant="autoRefunded"
      title={L(locale, "Visit booked & paid", "تم حجز الزيارة والدفع")}
      description={formatLocalDateTime(startAt)}
      actionLabel={L(locale, "View My Visits", "عرض زياراتي")}
      onAction={() => router.push("/patient/appointments")} />);
  return (
    <div className="grid gap-4 @min-[900px]:grid-cols-[1fr_380px]">
      <div className="flex flex-col gap-4">
        <M3Card variant="elevated" className="p-5">
          <h1 className="text-title-lg text-on-surface">
            {L(locale, "Visit Summary", "ملخص الزيارة")}</h1>
          <dl className="mt-3 flex flex-col gap-2 text-body-md">
            {[[L(locale, "Doctor", "الطبيب"), params.doctorName],
              [L(locale, "Branch", "الفرع"), params.branchName],
              [L(locale, "Visit type", "نوع الزيارة"), params.visitType],
              [L(locale, "When", "الموعد"), formatLocalDateTime(startAt)],
            ].map(([k, v]) => v ? (
              <div key={k} className="flex justify-between gap-4">
                <dt className="text-on-surface-variant">{k}</dt>
                <dd className="text-end text-on-surface">{v}</dd></div>) : null)}
          </dl>
          {holdLeft !== null && checkout && (
            <M3Chip variant="warning" icon="calendar" className="mt-3">
              {L(locale, "Slot held", "الموعد محجوز")} · {Math.floor(holdLeft / 60)}:
              {String(holdLeft % 60).padStart(2, "0")}</M3Chip>)}
        </M3Card>
        {conflict !== null && (
          <M3Card variant="outlined" className="p-5">
            <M3StateView variant="conflict"
              title={L(locale, "That slot was just taken", "تم حجز هذا الموعد للتو")}
              description={L(locale, "Pick one of these nearby slots instead.",
                "اختر أحد هذه المواعيد القريبة بدلًا من ذلك.")} />
            <div className="mt-3 flex flex-wrap gap-2">
              {conflict.map((s, i) => (
                <M3Chip key={i} variant="filter" onClick={() => {
                  setStartAt(slotStart(s) ?? "");
                  setEndAt(pickStr(s, ["end_at", "ends_at", "scheduled_end_at"]) ?? "");
                  setConflict(null);
                }}>{formatLocalDateTime(slotStart(s))}</M3Chip>
              ))}
            </div>
          </M3Card>
        )}
        {holdExpired && (
          <M3StateView variant="paymentDeclined"
            title={L(locale, "Your hold expired", "انتهت مدة الحجز المؤقت")}
            description={L(locale, "Please confirm the booking again to hold a new slot.",
              "يرجى تأكيد الحجز مجددًا لحجز موعد جديد.")}
            actionLabel={L(locale, "Hold slot again", "احجز الموعد مجددًا")}
            onAction={() => void createHold()} />
        )}
        <M3Card variant="outlined" className="flex flex-col gap-3 p-5">
          <div className="flex items-end gap-2">
            <M3TextField label={L(locale, "Promo code", "رمز الخصم")} value={promo}
              onChange={(e) => setPromo(e.target.value)} containerClassName="flex-1" />
            <M3Button variant="tonal" loading={busy} onClick={() => void validatePromo()}>
              {L(locale, "Apply", "تطبيق")}</M3Button>
          </div>
          {promoResult?.valid && <p className="text-body-md text-success">
            {L(locale, "Promo applied", "تم تطبيق الخصم")}
            {discount ? ` · −${money(discount, locale)}` : ""}</p>}
          <M3TextField label={L(locale, "Notes for the doctor (optional)", "ملاحظات للطبيب (اختياري)")}
            value={notes} onChange={(e) => setNotes(e.target.value)} />
        </M3Card>
      </div>
      <M3Card variant="filled" className="flex h-fit flex-col gap-4 p-5">
        <h2 className="text-title-md text-on-surface">{L(locale, "Payment", "الدفع")}</h2>
        <dl className="flex flex-col gap-2 text-body-md">
          {subtotal !== undefined && <div className="flex justify-between">
            <dt className="text-on-surface-variant">{L(locale, "Consultation fee", "رسوم الاستشارة")}</dt>
            <dd>{money(subtotal, locale)}</dd></div>}
          {!!discount && <div className="flex justify-between">
            <dt className="text-on-surface-variant">{L(locale, "Promo discount", "خصم الرمز")}</dt>
            <dd>−{money(discount, locale)}</dd></div>}
          <div className="flex justify-between">
            <dt className="text-on-surface-variant">VAT 0%</dt><dd>{money(0, locale)}</dd></div>
          <div className="flex justify-between text-title-md">
            <dt>{L(locale, "Total", "الإجمالي")}</dt>
            <dd>{total !== undefined ? money(total, locale) : "—"}</dd></div>
        </dl>
        <fieldset className="flex flex-col gap-1">
          <legend className="text-label-lg text-on-surface">
            {L(locale, "Payment method", "طريقة الدفع")}</legend>
          {METHODS.map((m) => (
            <M3Radio key={m} name="payment-method" value={m} checked={method === m}
              label={m === "ApplePay" ? "Apple Pay" : m === "STCPay" ? "STC Pay" : m}
              onChange={(v) => setMethod(v as PaymentMethod)} />
          ))}
        </fieldset>
        {error && <p role="alert" className="text-body-md text-error">{error}</p>}
        {!checkout ? (
          <M3Button fullWidth loading={busy} disabled={!startAt}
            onClick={() => void createHold()}>
            {L(locale, "Confirm booking & hold slot", "تأكيد الحجز وحجز الموعد")}</M3Button>
        ) : (
          <M3Button fullWidth loading={busy} onClick={() => void pay()}>
            {L(locale, "Pay", "ادفع")}{total !== undefined ? ` · ${money(total, locale)}` : ""}
          </M3Button>
        )}
      </M3Card>
    </div>
  );
}
export default CheckoutScreen;

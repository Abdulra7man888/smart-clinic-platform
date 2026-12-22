"use client";
/**
 * SCR-014 My Visits — 1:1 Figma 67:2725 Desktop / 66:2766 Mobile + Cancel dialog 66:3906.
 * Left card: Upcoming/Past/Cancelled appointments + action pill bar.
 * Right card (300px): Cancellation Policy summary.
 */
import { useState } from "react";
import { useRouter } from "next/navigation";
import {
  M3Button, M3Dialog, M3StateView, M3Tabs, M3TextField,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { errorMessage } from "@/features/auth/auth-api";
import {
  formatLocalDateTime, type AppointmentDto, type CursorPageMetaDto,
  type WaitlistEntryDto,
} from "@/features/scheduling/types";
import { L, LoadingOrError, money, pickStr, useLoad } from "./patient-shared";

type Tab = "upcoming" | "past" | "cancelled";
const TAB_STATUSES: Record<Tab, Set<string>> = {
  upcoming: new Set(["Scheduled", "CheckedIn", "InProgress", "PendingPayment"]),
  past: new Set(["Completed"]),
  cancelled: new Set(["Cancelled", "NoShow"]),
};

export function isUpcoming(a: AppointmentDto): boolean {
  const s = String(a.status ?? "").toLowerCase();
  return !["completed", "cancelled", "canceled", "noshow", "no_show"].includes(s);
}

export function VisitsScreen({ initialAppointments }: {
  initialAppointments?: AppointmentDto[];
}) {
  const auth = useAuth();
  const { locale } = useI18n();
  const router = useRouter();
  const [tab, setTab] = useState<Tab>("upcoming");
  const [selectedId, setSelectedId] = useState<string | null>(initialAppointments?.[0]?.id ?? null);
  const [cancelTarget, setCancelTarget] = useState<AppointmentDto | null>(null);
  const [rescheduleTarget, setRescheduleTarget] = useState<AppointmentDto | null>(null);
  const [reason, setReason] = useState("");
  const [newStart, setNewStart] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const { data, error: loadError, loading, reload } = useLoad(async () => {
    const query = tab === "past" ? "/appointments?status=Completed&limit=50" : "/appointments?limit=50";
    const [a, w] = await Promise.all([
      apiRequest<{ data: AppointmentDto[]; meta: CursorPageMetaDto }>(
        query,
        { ctx: auth.headersCtx(), onTokenRefreshed: auth.applyAuthResponse },
      ),
      apiRequest<{ data: WaitlistEntryDto[] }>("/waitlist?limit=20", {
        ctx: auth.headersCtx(),
        onTokenRefreshed: auth.applyAuthResponse,
      }).catch(() => ({ data: { data: [] as WaitlistEntryDto[] } })),
    ]);
    const allowed = TAB_STATUSES[tab];
    const filtered = (a.data.data ?? []).filter((appt) => allowed.has(appt.status));
    return { appointments: filtered, waitlist: w.data.data ?? [] };
  }, [tab, auth.activePatientProfileId], initialAppointments
    ? { appointments: initialAppointments, waitlist: [] as WaitlistEntryDto[] }
    : undefined);

  const appointments = data?.appointments ?? [];
  const activeAppt = appointments.find((a) => a.id === selectedId) ?? appointments[0] ?? null;

  async function act(fn: () => Promise<void>, ok: string) {
    setBusy(true);
    setError(null);
    try {
      await fn();
      setNotice(ok);
      setCancelTarget(null);
      setRescheduleTarget(null);
      await reload();
    } catch (e) {
      setError(errorMessage(e, locale));
    } finally {
      setBusy(false);
    }
  }

  async function openCancel(a: AppointmentDto) {
    setCancelTarget(a);
    setReason("");
    try {
      const { data: fresh } = await apiRequest<AppointmentDto>(
        `/appointments/${a.id}`,
        { ctx: auth.headersCtx(), onTokenRefreshed: auth.applyAuthResponse },
      );
      setCancelTarget(fresh);
    } catch { /* keep list copy */ }
  }

  const policy = cancelTarget?.cancellation_policy_preview;

  return (
    <div className="grid gap-5 @min-[900px]:grid-cols-[1fr_300px]">
      {/* Left Main Card: Upcoming Appointments (Figma 67:2725) */}
      <div className="flex min-w-0 flex-col gap-4">
        <section className="min-w-0 rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-4 @min-[640px]:p-6">
          <div className="flex items-center justify-between gap-3">
            <h2 className="text-title-md text-on-surface">
              {tab === "upcoming"
                ? L(locale, "Upcoming Appointments", "المواعيد القادمة")
                : tab === "past"
                  ? L(locale, "Past Appointments", "المواعيد السابقة")
                  : L(locale, "Cancelled Appointments", "المواعيد الملغاة")}
            </h2>
            <span className="rounded-m3-full bg-primary-container px-3 py-1 text-label-sm text-on-primary-container">
              {`${appointments.length} ${
                tab === "upcoming"
                  ? L(locale, "Upcoming", "قادم")
                  : tab === "past"
                    ? L(locale, "Past", "سابق")
                    : L(locale, "Cancelled", "ملغى")
              }`}
            </span>
          </div>

          <div className="mt-3">
            <M3Tabs
              ariaLabel={L(locale, "Visits", "الزيارات")}
              value={tab}
              onChange={(v) => setTab(v as Tab)}
              tabs={[
                { value: "upcoming", label: L(locale, "Upcoming", "القادمة") },
                { value: "past", label: L(locale, "Past", "السابقة") },
                { value: "cancelled", label: L(locale, "Cancelled", "الملغاة") },
              ]}
            />
          </div>

          {notice && <p role="status" className="mt-3 text-body-md text-success">{notice}</p>}
          {error && <p role="alert" className="mt-3 text-body-md text-error">{error}</p>}

          <div className="mt-4">
            <LoadingOrError loading={loading && !data} error={loadError} onRetry={() => void reload()} />
            {data && appointments.length === 0 && !loading ? (
              <M3StateView
                variant="empty"
                title={L(locale, "No visits here yet", "لا زيارات هنا بعد")}
                actionLabel={L(locale, "Book a Visit", "احجز زيارة")}
                onAction={() => router.push("/patient/doctors")}
              />
            ) : (
              <div className="flex flex-col gap-3">
                {appointments.map((a) => {
                  const selected = activeAppt?.id === a.id;
                  const docName = pickStr(a, ["doctor_name", "doctor_full_name"]);
                  const pillTone =
                    a.status === "CheckedIn" || a.status === "InProgress"
                      ? "bg-primary-container text-on-primary-container"
                      : a.status === "Scheduled" || a.status === "Completed"
                        ? "bg-success-container text-on-success-container"
                        : "bg-error-container text-on-error-container";
                  return (
                    <button
                      key={a.id}
                      type="button"
                      onClick={() => setSelectedId(a.id)}
                      className={`flex w-full items-center justify-between gap-4 rounded-m3-md border px-4 py-3.5 text-start transition-colors ${
                        selected
                          ? "border-primary bg-surface-container-low"
                          : "border-outline-variant bg-surface-container-low hover:border-outline"
                      }`}
                    >
                      <div className="min-w-0">
                        <p className="truncate text-title-sm text-on-surface">
                          {`${formatLocalDateTime(a.scheduled_start_at)} · ${docName ?? a.appointment_number}`}
                        </p>
                        <p className="mt-0.5 truncate text-body-sm text-on-surface-variant">
                          {[a.appointment_number, `${a.visit_type} ${L(locale, "Visit", "زيارة")}`].join(" · ")}
                        </p>
                      </div>
                      <span className={`shrink-0 rounded-m3-full px-3 py-1 text-label-sm ${pillTone}`}>
                        {a.status}
                      </span>
                    </button>
                  );
                })}
              </div>
            )}
          </div>

          {activeAppt && isUpcoming(activeAppt) && (
            <div className="mt-5 flex flex-wrap items-center gap-2.5">
              <M3Button onClick={() => router.push(`/patient/appointments/${activeAppt.id}/triage`)}>
                {L(locale, "Check In", "تسجيل الوصول")}
              </M3Button>
              <M3Button
                variant="tonal"
                onClick={() => {
                  setRescheduleTarget(activeAppt);
                  setNewStart("");
                  setReason("");
                }}
              >
                {L(locale, "Reschedule", "إعادة جدولة")}
              </M3Button>
              <button
                type="button"
                onClick={() => void openCancel(activeAppt)}
                className="inline-flex h-10 items-center justify-center rounded-m3-full bg-error-container px-5 text-label-lg text-on-error-container transition-opacity hover:opacity-90"
              >
                {L(locale, "Cancel Visit", "إلغاء الزيارة")}
              </button>
              <M3Button
                variant="outlined"
                loading={busy}
                onClick={() =>
                  void act(async () => {
                    await apiRequest(`/appointments/${activeAppt.id}/check-in`, {
                      method: "POST",
                      ctx: auth.headersCtx(),
                      body: {},
                    });
                  }, L(locale, "Checked in.", "تم تسجيل الوصول."))
                }
              >
                {L(locale, "Confirm Arrival", "تأكيد الحضور")}
              </M3Button>
            </div>
          )}
        </section>

        {!!data?.waitlist.length && (
          <section className="rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-5">
            <h2 className="text-title-md text-on-surface">{L(locale, "Waitlist", "قائمة الانتظار")}</h2>
            <ul className="mt-3 flex flex-col gap-3">
              {data.waitlist.map((w) => (
                <li
                  key={w.id}
                  className="flex flex-wrap items-center justify-between gap-3 rounded-m3-md border border-outline-variant bg-surface-container-low px-4 py-3"
                >
                  <span className="text-body-md text-on-surface">
                    {pickStr(w, ["doctor_name"]) ?? w.doctor_id} · {w.status}
                    {w.offered_slot_start_at ? ` · ${formatLocalDateTime(w.offered_slot_start_at)}` : ""}
                  </span>
                  {w.offered_slot_start_at && (
                    <M3Button
                      loading={busy}
                      onClick={() =>
                        void act(async () => {
                          await apiRequest(`/waitlist/${w.id}/book`, {
                            method: "POST",
                            ctx: auth.headersCtx(),
                            body: {},
                          });
                        }, L(locale, "Waitlist slot booked.", "تم حجز موعد قائمة الانتظار."))
                      }
                    >
                      {L(locale, "Accept Offer", "قبول العرض")}
                    </M3Button>
                  )}
                </li>
              ))}
            </ul>
          </section>
        )}
      </div>

      {/* Right Card: Cancellation Policy (300px — Figma 67:2725) */}
      <aside className="h-fit rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-5">
        <h2 className="text-title-md text-on-surface">
          {L(locale, "Cancellation Policy", "سياسة الإلغاء")}
        </h2>
        <dl className="mt-4 flex flex-col gap-3.5">
          <div>
            <dt className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">
              {L(locale, "Free Cancel", "إلغاء مجاني")}
            </dt>
            <dd className="mt-0.5 text-title-sm text-on-surface">
              {L(locale, "Until 12–24 hours before visit", "حتى 12–24 ساعة قبل الموعد")}
            </dd>
          </div>
          <div>
            <dt className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">
              {L(locale, "Today's Visit", "زيارة اليوم")}
            </dt>
            <dd className="mt-0.5 text-title-sm text-on-surface">
              {L(locale, "Free reschedule available", "إعادة الجدولة المجانية متاحة")}
            </dd>
          </div>
        </dl>
      </aside>

      <M3Dialog
        open={!!cancelTarget}
        onClose={() => setCancelTarget(null)}
        icon="warning"
        destructive
        title={L(locale, "Cancel Visit?", "إلغاء الزيارة؟")}
        confirmLabel={busy ? L(locale, "Cancelling…", "جارٍ الإلغاء…") : L(locale, "Cancel Visit", "إلغاء الزيارة")}
        cancelLabel={L(locale, "Keep Visit", "الاحتفاظ بالزيارة")}
        onConfirm={() =>
          cancelTarget &&
          void act(async () => {
            await apiRequest(`/appointments/${cancelTarget.id}/cancel`, {
              method: "POST",
              ctx: auth.headersCtx(),
              onTokenRefreshed: auth.applyAuthResponse,
              body: {
                cancellation_reason: reason.trim().length >= 3
                  ? reason.trim()
                  : "Cancelled by patient",
              },
            });
          }, L(locale, "Visit cancelled.", "تم إلغاء الزيارة."))
        }
      >
        <div className="flex flex-col gap-3">
          <p>
            {policy?.is_free_cancellation
              ? L(locale, "You can cancel free of charge within the free window.", "يمكنك الإلغاء مجانًا ضمن فترة الإلغاء المجاني.")
              : L(locale, "Late cancellation fees may apply per clinic policy.", "قد تنطبق رسوم إلغاء متأخر حسب سياسة العيادة.")}
          </p>
          {policy && (policy.estimated_late_fee !== undefined || policy.estimated_refund !== undefined) && (
            <p className="text-body-md">
              {policy.estimated_late_fee !== undefined &&
                `${L(locale, "Late fee", "رسوم التأخير")}: ${money(policy.estimated_late_fee, locale, policy.currency)} `}
              {policy.estimated_refund !== undefined &&
                `${L(locale, "Refund", "الاسترداد")}: ${money(policy.estimated_refund, locale, policy.currency)}`}
            </p>
          )}
          <M3TextField
            label={L(locale, "Reason (optional)", "السبب (اختياري)")}
            value={reason}
            onChange={(e) => setReason(e.target.value)}
          />
        </div>
      </M3Dialog>

      <M3Dialog
        open={!!rescheduleTarget}
        onClose={() => setRescheduleTarget(null)}
        icon="calendar"
        title={L(locale, "Reschedule Visit", "إعادة جدولة الزيارة")}
        confirmLabel={L(locale, "Reschedule", "إعادة الجدولة")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() =>
          rescheduleTarget &&
          newStart &&
          void act(async () => {
            const start = new Date(newStart);
            const oldMs =
              rescheduleTarget.scheduled_end_at && rescheduleTarget.scheduled_start_at
                ? new Date(rescheduleTarget.scheduled_end_at).getTime() -
                  new Date(rescheduleTarget.scheduled_start_at).getTime()
                : 30 * 60000;
            await apiRequest(`/appointments/${rescheduleTarget.id}/reschedule`, {
              method: "POST",
              ctx: auth.headersCtx(),
              body: {
                new_start_at: start.toISOString(),
                new_end_at: new Date(start.getTime() + oldMs).toISOString(),
                reason,
              },
            });
          }, L(locale, "Visit rescheduled.", "تمت إعادة جدولة الزيارة."))
        }
      >
        <div className="flex flex-col gap-3">
          <M3TextField
            label={L(locale, "New date & time", "التاريخ والوقت الجديد")}
            type="datetime-local"
            value={newStart}
            onChange={(e) => setNewStart(e.target.value)}
          />
          <M3TextField
            label={L(locale, "Reason (optional)", "السبب (اختياري)")}
            value={reason}
            onChange={(e) => setReason(e.target.value)}
          />
        </div>
      </M3Dialog>
    </div>
  );
}

export default VisitsScreen;

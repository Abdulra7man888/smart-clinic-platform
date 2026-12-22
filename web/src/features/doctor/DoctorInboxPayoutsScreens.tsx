"use client";

import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  M3Badge,
  M3BarTrendChart,
  M3Card,
  M3ChatThread,
  M3ResponsiveTable,
  M3SafetyBanner,
  M3StateView,
  M3StatsGrid,
  M3StatusBadge,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import {
  formatRelativeDeadline,
  type FollowUpThreadSummaryDto,
} from "@/features/consultations/asyncTypes";
import { formatPatientDisplayName } from "@/features/consultations/types";
import { useFollowUpThread } from "@/features/consultations/useFollowUpThread";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-038 — Doctor Post-Visit Follow-Up Inbox (`/doctor/follow-up`).
 * Wired to live `GET /doctors/me/follow-up-threads`, `GET/POST /encounters/{id}/follow-up-messages`,
 * `POST .../read`, and real-time `/ws/v1` `follow_up.{encounterId}`.
 */
export function DoctorFollowUpInboxScreen() {
  const { locale } = useI18n();
  const { accessToken, user, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { showToast } = useToast();

  const [threads, setThreads] = useState<FollowUpThreadSummaryDto[]>([]);
  const [selectedEncounterId, setSelectedEncounterId] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadThreads = useCallback(async () => {
    if (isHydrating || !accessToken) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const res = await apiRequest<{ data: FollowUpThreadSummaryDto[] }>(
        "/doctors/me/follow-up-threads?limit=30",
        { ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
      );
      setThreads(res.data.data);
      setSelectedEncounterId((prev) =>
        prev && res.data.data.some((t) => t.encounter_id === prev)
          ? prev
          : (res.data.data[0]?.encounter_id ?? null),
      );
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale]);

  useEffect(() => {
    void loadThreads();
  }, [loadThreads]);

  const handleReadMarked = useCallback((encId: string) => {
    setThreads((prev) =>
      prev.map((t) => (t.encounter_id === encId ? { ...t, unread_count: 0 } : t)),
    );
  }, []);

  const activeThread = useFollowUpThread({
    encounterId: selectedEncounterId,
    accessToken,
    currentUserId: user?.id ?? null,
    viewerRole: "Doctor",
    locale,
    enabled: !isHydrating && Boolean(accessToken && selectedEncounterId),
    getHeadersCtx: headersCtx,
    onTokenRefreshed: applyAuthResponse,
    onReadMarked: handleReadMarked,
  });

  const selectedSummary = useMemo(
    () => threads.find((t) => t.encounter_id === selectedEncounterId) ?? threads[0] ?? null,
    [selectedEncounterId, threads],
  );

  const handleReply = async (body: string) => {
    try {
      await activeThread.sendMessage(body);
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    }
  };

  return (
    <M3AppShell
      title={L(locale, "Follow-Up Inbox", "صندوق المتابعة")}
      activePath="/doctor/follow-up"
    >
      <div className="grid min-w-0 gap-4">
        {error && (
          <M3SafetyBanner
            variant="warning"
            title={L(locale, "Could not load follow-up inbox", "تعذّر تحميل صندوق المتابعة")}
            description={error}
          />
        )}

        {loading ? (
          <M3StateView
            variant="loading"
            title={L(locale, "Loading post-visit follow-up threads…", "جارٍ تحميل محادثات المتابعة…")}
          />
        ) : threads.length === 0 ? (
          <M3StateView
            variant="empty"
            title={L(locale, "No active follow-up threads", "لا توجد محادثات متابعة نشطة")}
            description={L(
              locale,
              "Completed video visits and async consultations with active follow-up windows appear here.",
              "تظهر هنا محادثات المتابعة للزيارات المرئية والكتابية المكتملة خلال نافذة المتابعة.",
            )}
          />
        ) : (
          <div className="grid min-w-0 gap-4 @min-[880px]:grid-cols-[minmax(0,1fr)_minmax(0,1.7fr)]">
            <M3Card
              variant="outlined"
              title={L(locale, "Patient Threads", "محادثات المرضى")}
              aside={<M3Badge tone="neutral">{threads.length}</M3Badge>}
            >
              <div className="grid gap-2.5">
                {threads.map((item) => {
                  const patientName = formatPatientDisplayName(item.patient, locale);
                  return (
                    <button
                      key={item.encounter_id}
                      type="button"
                      onClick={() => setSelectedEncounterId(item.encounter_id)}
                      className={`w-full rounded-m3-md border p-3 text-start transition-colors ${
                        selectedSummary?.encounter_id === item.encounter_id
                          ? "border-primary bg-primary-container/25"
                          : "border-outline-variant bg-surface-container-low hover:bg-surface-container"
                      }`}
                    >
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <span className="text-title-sm font-medium text-on-surface">
                          {patientName}
                        </span>
                        {item.unread_count > 0 ? (
                          <M3Badge tone="primary">
                            {L(locale, `${item.unread_count} unread`, `${item.unread_count} غير مقروءة`)}
                          </M3Badge>
                        ) : (
                          <M3Badge tone="neutral">
                            {L(locale, "Up to date", "مقروءة")}
                          </M3Badge>
                        )}
                      </div>
                      <p className="mt-1 text-body-sm text-on-surface-variant">
                        {item.patient.mrn} ·{" "}
                        {L(
                          locale,
                          `${item.remaining_patient_messages} patient msgs left`,
                          `متبقي ${item.remaining_patient_messages} رسائل للمريض`,
                        )}{" "}
                        · {L(locale, "Closes", "تنتهي")}{" "}
                        {formatRelativeDeadline(item.expires_at, locale)}
                      </p>
                    </button>
                  );
                })}
              </div>
            </M3Card>

            {selectedSummary && (
              <M3Card
                variant="outlined"
                title={formatPatientDisplayName(selectedSummary.patient, locale)}
                aside={
                  <div className="flex flex-wrap items-center gap-1.5">
                    <M3Badge tone={activeThread.isExpired ? "error" : "primary"}>
                      {activeThread.isExpired
                        ? L(locale, "Expired", "منتهية")
                        : L(
                            locale,
                            `${activeThread.remainingPatientMessages} patient msgs left`,
                            `متبقي ${activeThread.remainingPatientMessages} رسائل`,
                          )}
                    </M3Badge>
                    <M3Badge tone={activeThread.wsStatus === "connected" ? "success" : "neutral"}>
                      {activeThread.wsStatus === "connected"
                        ? L(locale, "Live", "مباشر")
                        : L(locale, "Syncing", "مزامنة")}
                    </M3Badge>
                  </div>
                }
              >
                <p className="mb-3 text-body-sm text-on-surface-variant">
                  {selectedSummary.patient.mrn} ·{" "}
                  {L(locale, "Window closes", "تنتهي النافذة")}{" "}
                  {formatRelativeDeadline(
                    activeThread.expiresAt ?? selectedSummary.expires_at,
                    locale,
                  )}
                </p>
                {activeThread.error && (
                  <div className="mb-3">
                    <M3SafetyBanner
                      variant="warning"
                      title={L(locale, "Could not load thread", "تعذّر تحميل المحادثة")}
                      description={activeThread.error}
                    />
                  </div>
                )}

                {activeThread.loading ? (
                  <M3StateView
                    variant="loading"
                    title={L(locale, "Loading follow-up messages…", "جارٍ تحميل رسائل المتابعة…")}
                  />
                ) : (
                  <M3ChatThread
                    messages={activeThread.messages}
                    disabled={activeThread.isExpired || activeThread.sending}
                    onSend={(text) => void handleReply(text)}
                    placeholder={
                      activeThread.isExpired
                        ? L(locale, "Follow-up window expired", "انتهت فترة المتابعة")
                        : L(locale, "Reply to patient follow-up…", "اكتب ردك للمريض…")
                    }
                    sendLabel={L(locale, "Send reply", "إرسال الرد")}
                    quickReplies={
                      activeThread.isExpired
                        ? undefined
                        : locale === "ar"
                          ? [
                              "شكرًا للمتابعة، استمر على الخطة العلاجية الحالية.",
                              "يرجى حجز موعد متابعة لمراجعة الأعراض سريريًا.",
                            ]
                          : [
                              "Thanks for the update — continue your current care plan.",
                              "Please schedule a follow-up visit so we can reassess in detail.",
                            ]
                    }
                  />
                )}
              </M3Card>
            )}
          </div>
        )}
      </div>
    </M3AppShell>
  );
}

export function DoctorPayoutsScreen() {
  const { locale } = useI18n();
  return (
    <M3AppShell title={L(locale, "Activity & Payouts", "النشاط والمستحقات")} activePath="/doctor/payouts">
      <div className="grid gap-4">
        <M3StatsGrid
          items={[
            { label: L(locale, "Visits This Month", "زيارات هذا الشهر"), value: 142, detail: L(locale, "Video 68% · In-Person 32%", "مرئية ٦٨٪ · حضورية ٣٢٪"), tone: "primary" },
            { label: L(locale, "Earnings This Month", "مستحقات هذا الشهر"), value: "31,240 SAR", detail: L(locale, "Next transfer: 1st of month", "التحويل القادم: ١ الشهر"), tone: "success" },
            { label: L(locale, "Avg Rating", "متوسط التقييم"), value: "4.9 / 5", detail: "88 patient reviews" },
            { label: L(locale, "Pending Claims", "مطالبات معلّقة"), value: 6, detail: "Insurance clearing", tone: "warning" },
          ]}
        />

        <M3BarTrendChart
          title={L(locale, "Completed Visits Trend", "اتجاه الزيارات المكتملة")}
          subtitle={L(locale, "Last 6 months", "آخر ٦ أشهر")}
          points={[
            { label: "Jul", value: 118 },
            { label: "Aug", value: 124 },
            { label: "Sep", value: 131 },
            { label: "Oct", value: 129 },
            { label: "Nov", value: 138 },
            { label: "Dec", value: 142 },
          ]}
        />

        <M3ResponsiveTable
          ariaLabel={L(locale, "Doctor payout statements", "كشوف المستحقات")}
          columns={[L(locale, "Period", "الفترة"), L(locale, "Visits", "الزيارات"), L(locale, "Net Payout", "صافي المبلغ"), L(locale, "Status", "الحالة")]}
          rows={[
            { id: "p1", cells: ["Nov 2026", "138", "30,360 SAR", <M3StatusBadge key="p1" status="Paid" locale={locale} />] },
            { id: "p2", cells: ["Oct 2026", "129", "28,380 SAR", <M3StatusBadge key="p2" status="Paid" locale={locale} />] },
          ]}
        />
        <div className="flex justify-end">
          <M3Badge tone="neutral">SCR-039 · Tax Reconciled</M3Badge>
        </div>
      </div>
    </M3AppShell>
  );
}

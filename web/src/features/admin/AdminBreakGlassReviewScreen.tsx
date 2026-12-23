"use client";

import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  M3Badge,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3Dialog,
  M3Row,
  M3SafetyBanner,
  M3Select,
  M3StateView,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import type {
  AdminPrivacyRequestListResponseDto,
  BreakGlassEventDetailDto,
  BreakGlassEventDto,
  BreakGlassEventListResponseDto,
} from "@/lib/admin-governance-api";
import type { PrivacyRequestDto } from "@/lib/engagement-privacy-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { useClinicRealtime } from "@/lib/ws-client";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-061 — Emergency Access (Break-Glass) Review Queue, Forensics & Privacy Rights Processing
 * (`/admin/break-glass`). Wired live to `GET /admin/break-glass-events*`,
 * `POST /compliance/break-glass/{id}/review`, `GET /admin/privacy-requests`,
 * `POST /admin/privacy-requests/{id}/process`, and `/ws/v1` `clinic.{clinicId}.compliance_alerts`.
 */
export function AdminBreakGlassReviewScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [reviewFilter, setReviewFilter] = useState("");
  const [events, setEvents] = useState<BreakGlassEventDto[]>([]);
  const [privacyQueue, setPrivacyQueue] = useState<PrivacyRequestDto[]>([]);
  const [detail, setDetail] = useState<BreakGlassEventDetailDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Break-glass review dialog
  const [reviewTarget, setReviewTarget] = useState<{ ev: BreakGlassEventDto; status: "ReviewedApproved" | "FlaggedViolation" } | null>(null);
  const [reviewNotes, setReviewNotes] = useState("");

  // Privacy request processing dialog
  const [privacyTarget, setPrivacyTarget] = useState<{ req: PrivacyRequestDto; decision: "ExecuteAnonymization" | "Reject" } | null>(null);
  const [rejectReason, setRejectReason] = useState("");

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadData = useCallback(async () => {
    if (isHydrating || !accessToken || !activeClinicId) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const ctx = headersRef.current();
      const q = reviewFilter ? `&review_status=${encodeURIComponent(reviewFilter)}` : "";
      const [bgRes, privRes] = await Promise.all([
        apiRequest<BreakGlassEventListResponseDto>(`/admin/break-glass-events?limit=50${q}`, {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }),
        apiRequest<AdminPrivacyRequestListResponseDto>("/admin/privacy-requests?page=1&per_page=50", {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }),
      ]);
      setEvents(bgRes.data.data);
      setPrivacyQueue(privRes.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, activeClinicId, isHydrating, locale, reviewFilter]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const channels = useMemo(
    () => (activeClinicId ? [`clinic.${activeClinicId}.compliance_alerts`] : []),
    [activeClinicId],
  );
  useClinicRealtime({
    accessToken,
    channels,
    enabled: !isHydrating && Boolean(accessToken && activeClinicId),
    onEvent: () => {
      void loadData();
    },
  });

  const handleOpenDetail = async (ev: BreakGlassEventDto) => {
    setBusy(true);
    try {
      const res = await apiRequest<BreakGlassEventDetailDto>(`/admin/break-glass-events/${ev.id}`, {
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setDetail(res.data);
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleReviewSubmit = async () => {
    if (!reviewTarget) return;
    if (reviewNotes.trim().length < 10) {
      showToast(L(locale, "Please enter at least 10 characters of review notes.", "يرجى إدخال 10 أحرف على الأقل لملاحظات المراجعة."));
      return;
    }
    setBusy(true);
    try {
      await apiRequest(`/compliance/break-glass/${reviewTarget.ev.id}/review`, {
        method: "POST",
        body: {
          admin_review_status: reviewTarget.status,
          admin_review_notes: reviewNotes.trim(),
        },
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setReviewTarget(null);
      setReviewNotes("");
      showToast(L(locale, "Compliance review recorded", "تم حفظ قرار مراجعة الامتثال"));
      await loadData();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleProcessPrivacy = async () => {
    if (!privacyTarget) return;
    if (privacyTarget.decision === "Reject" && rejectReason.trim().length < 5) {
      showToast(L(locale, "Please enter at least 5 characters for the rejection reason.", "يرجى إدخال 5 أحرف على الأقل لسبب الرفض."));
      return;
    }
    setBusy(true);
    try {
      await apiRequest(`/admin/privacy-requests/${privacyTarget.req.id}/process`, {
        method: "POST",
        body: {
          decision: privacyTarget.decision,
          reason: privacyTarget.decision === "Reject" ? rejectReason.trim() : undefined,
        },
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setPrivacyTarget(null);
      setRejectReason("");
      showToast(L(locale, "Privacy request processed", "تم تنفيذ قرار طلب الخصوصية"));
      await loadData();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  return (
    <M3AppShell title={L(locale, "Emergency Access", "الوصول الطارئ")} activePath="/admin/break-glass">
      <div className="grid min-w-0 max-w-full gap-4">
        <M3SafetyBanner
          variant="warning"
          title={L(locale, "Health Data Emergency Access Oversight", "رقابة الوصول الطارئ للبيانات الصحية")}
          description={L(locale, "Every emergency access grant is strictly read-only, expires automatically, and requires Compliance Officer sign-off.", "كل منح للوصول الطارئ للقراءة فقط وينتهي تلقائياً ويتطلب اعتماد مسؤول الامتثال.")}
        />

        <div className="flex flex-wrap items-end justify-between gap-2">
          <div className="min-w-[200px]">
            <M3Select label={L(locale, "Review Status", "حالة المراجعة")} value={reviewFilter} onChange={(e) => setReviewFilter(e.target.value)}>
              <option value="">{L(locale, "All emergency events", "جميع الأحداث")}</option>
              <option value="PendingReview">{L(locale, "Pending Review", "بانتظار المراجعة")}</option>
              <option value="ReviewedApproved">{L(locale, "Approved", "معتمد")}</option>
              <option value="FlaggedViolation">{L(locale, "Flagged Violation", "مخالفة مرصودة")}</option>
            </M3Select>
          </div>
        </div>

        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading compliance queue…", "جارٍ تحميل قائمة الامتثال…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadData()} />
        ) : (
          <>
            <M3Card variant="outlined" title={L(locale, "Emergency Access Events", "أحداث الوصول الطارئ")}>
              <div className="grid gap-2.5">
                {events.length === 0 ? (
                  <p className="text-body-sm text-on-surface-variant">{L(locale, "No emergency access events matching this filter.", "لا توجد أحداث وصول طارئ مطابقة.")}</p>
                ) : (
                  events.map((ev) => (
                    <M3Row
                      key={ev.id}
                      icon="warning"
                      title={L(locale, `Emergency Grant · ${new Date(ev.granted_at).toLocaleString()}`, `وصول طارئ · ${new Date(ev.granted_at).toLocaleString("ar-SA")}`)}
                      detail={ev.clinical_justification}
                      status={<M3StatusBadge status={ev.admin_review_status === "ReviewedApproved" ? "Completed" : ev.admin_review_status === "FlaggedViolation" ? "Failed" : "Pending"} locale={locale} />}
                      actions={
                        <div className="flex flex-wrap gap-1.5">
                          <M3Button variant="text" disabled={busy} onClick={() => void handleOpenDetail(ev)}>{L(locale, "Inspect Trail", "فحص السجل")}</M3Button>
                          {ev.admin_review_status === "PendingReview" && (
                            <>
                              <M3Button variant="outlined" onClick={() => { setReviewTarget({ ev, status: "FlaggedViolation" }); setReviewNotes(""); }}>{L(locale, "Flag", "مخالفة")}</M3Button>
                              <M3Button variant="filled" onClick={() => { setReviewTarget({ ev, status: "ReviewedApproved" }); setReviewNotes("Verified legitimate clinical emergency"); }}>{L(locale, "Approve", "اعتماد")}</M3Button>
                            </>
                          )}
                        </div>
                      }
                    />
                  ))
                )}
              </div>
            </M3Card>

            <M3Card variant="outlined" title={L(locale, "Patient Data Privacy Requests", "طلبات خصوصية بيانات المرضى")}>
              <div className="grid gap-2.5">
                {privacyQueue.length === 0 ? (
                  <p className="text-body-sm text-on-surface-variant">{L(locale, "No privacy export or erasure requests in queue.", "لا توجد طلبات خصوصية أو محو بيانات حالياً.")}</p>
                ) : (
                  privacyQueue.map((r) => (
                    <M3Row
                      key={r.id}
                      icon={r.request_type === "DataExport" ? "download" : "delete"}
                      title={r.request_type === "DataExport" ? L(locale, "Data Export Request", "طلب تصدير البيانات") : L(locale, "Account & Personal Data Erasure Request", "طلب محو البيانات")}
                      detail={r.statutory_retention_note ?? L(locale, `Requested ${new Date(r.requested_at).toLocaleDateString()}`, `تاريخ الطلب: ${new Date(r.requested_at).toLocaleDateString("ar-SA")}`)}
                      status={<M3StatusBadge status={r.status === "Completed" || r.status === "PartiallyRetained" ? "Completed" : r.status === "Rejected" ? "Failed" : "Pending"} locale={locale} />}
                      actions={
                        r.status === "Requested" || r.status === "Verifying" || r.status === "Processing" ? (
                          <div className="flex flex-wrap gap-1.5">
                            <M3Button variant="outlined" onClick={() => { setPrivacyTarget({ req: r, decision: "Reject" }); setRejectReason(""); }}>{L(locale, "Reject", "رفض")}</M3Button>
                            <M3Button variant="filled" onClick={() => setPrivacyTarget({ req: r, decision: "ExecuteAnonymization" })}>
                              {r.request_type === "DataExport" ? L(locale, "Approve Export", "اعتماد التصدير") : L(locale, "Execute Anonymization", "تنفيذ الإخفاء")}
                            </M3Button>
                          </div>
                        ) : undefined
                      }
                    />
                  ))
                )}
              </div>
            </M3Card>
          </>
        )}
      </div>

      <M3BottomSheet open={detail !== null} onClose={() => setDetail(null)} title={L(locale, "Emergency Access Audit Trail", "سجل تدقيق الوصول الطارئ")}>
        {detail && (
          <div className="grid gap-3 text-body-sm">
            <p><strong>{L(locale, "Justification:", "المبرر:")}</strong> {detail.event.clinical_justification}</p>
            <div className="flex flex-wrap gap-2">
              <M3Badge tone="error">{detail.trigger_audit_log.severity}</M3Badge>
              <M3Badge tone="primary">{detail.trigger_audit_log.action}</M3Badge>
              <M3Badge tone="neutral">{L(locale, `${detail.session_phi_reads.length} record reads logged`, `${detail.session_phi_reads.length} عملية قراءة مسجلة`)}</M3Badge>
            </div>
            {detail.session_phi_reads.map((rd) => (
              <M3Row key={rd.id} icon="shield" title={`${rd.action} · ${rd.target_entity_type}`} detail={new Date(rd.created_at).toLocaleString(locale === "ar" ? "ar-SA" : "en-US")} />
            ))}
          </div>
        )}
      </M3BottomSheet>

      <M3Dialog open={reviewTarget !== null} onClose={() => setReviewTarget(null)} icon="warning" destructive={reviewTarget?.status === "FlaggedViolation"} title={reviewTarget?.status === "FlaggedViolation" ? L(locale, "Flag Emergency Access Violation?", "رصد مخالفة وصول طارئ؟") : L(locale, "Approve Emergency Access Audit?", "اعتماد مراجعة الوصول الطارئ؟")} confirmLabel={busy ? L(locale, "Saving…", "جارٍ الحفظ…") : L(locale, "Confirm", "تأكيد")} cancelLabel={L(locale, "Cancel", "إلغاء")} onConfirm={() => void handleReviewSubmit()}>
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Compliance Review Notes", "ملاحظات مراجعة الامتثال")} value={reviewNotes} onChange={(e) => setReviewNotes(e.target.value)} />
        </div>
      </M3Dialog>

      <M3Dialog open={privacyTarget !== null} onClose={() => setPrivacyTarget(null)} icon={privacyTarget?.decision === "Reject" ? "warning" : "verified_user"} destructive={privacyTarget?.req.request_type === "RightToErasure" || privacyTarget?.decision === "Reject"} title={privacyTarget?.decision === "Reject" ? L(locale, "Reject Privacy Request?", "رفض طلب الخصوصية؟") : L(locale, "Process Privacy Request?", "تنفيذ طلب الخصوصية؟")} confirmLabel={busy ? L(locale, "Processing…", "جارٍ التنفيذ…") : L(locale, "Confirm", "تأكيد")} cancelLabel={L(locale, "Cancel", "إلغاء")} onConfirm={() => void handleProcessPrivacy()}>
        <div className="grid gap-3">
          <p className="text-body-sm text-on-surface-variant">
            {privacyTarget?.decision === "Reject"
              ? L(locale, "Provide the compliance reason for rejecting this request.", "أدخل سبب رفض طلب الخصوصية.")
              : privacyTarget?.req.request_type === "RightToErasure"
                ? L(locale, "Direct personal identifiers will be permanently anonymized while preserving statutory clinical & tax records.", "سيتم إخفاء البيانات التعريفية نهائياً مع الاحتفاظ بالسجلات الطبية والضريبية النظامية.")
                : L(locale, "Marks the portable data export ready for secure download by the user.", "سيتم تجهيز أرشيف البيانات للتحميل الآمن من قِبل المستخدم.")}
          </p>
          {privacyTarget?.decision === "Reject" && (
            <M3TextField label={L(locale, "Rejection Reason", "سبب الرفض")} value={rejectReason} onChange={(e) => setRejectReason(e.target.value)} />
          )}
        </div>
      </M3Dialog>
    </M3AppShell>
  );
}

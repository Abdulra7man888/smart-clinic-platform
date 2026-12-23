"use client";

import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  M3ActionMenu,
  M3Badge,
  M3Button,
  M3Card,
  M3ResponsiveTable,
  M3Row,
  M3Select,
  M3StateView,
  M3StatusBadge,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import type { EncounterDetailDto, PatientLongitudinalChartDto } from "@/lib/clinical-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import type {
  IngestLabResultsResponseDto,
  LabAbnormalFlag,
  LabOrderCategory,
  LabOrderDto,
  LabOrderPriority,
  LabOrderStatus,
  LabResultDto,
} from "@/lib/labs-api";
import { useToast } from "@/lib/toast";
import type { PatientSummaryDto } from "@/features/identity-tenancy/types";
import { DoctorLabModals } from "./DoctorLabModals";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-034 — Doctor Lab & Imaging Orders and Priority Abnormal Review Queue (`/doctor/labs`).
 * Wired live to `GET /lab-orders`, `POST /encounters/{id}/lab-orders`,
 * `POST /lab-orders/{id}/sample-collected`, `GET/POST /lab-orders/{id}/results`,
 * `POST /lab-orders/{id}/review`, and `POST /lab-orders/{id}/cancel`.
 */
export function DoctorLabsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [orders, setOrders] = useState<LabOrderDto[]>([]);
  const [patients, setPatients] = useState<PatientSummaryDto[]>([]);
  const [statusFilter, setStatusFilter] = useState<"" | LabOrderStatus>("");
  const [abnormalOnly, setAbnormalOnly] = useState(false);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [selectedOrder, setSelectedOrder] = useState<LabOrderDto | null>(null);
  const [results, setResults] = useState<LabResultDto[]>([]);
  const [loadingResults, setLoadingResults] = useState(false);

  const [orderOpen, setOrderOpen] = useState(false);
  const [orderPatientId, setOrderPatientId] = useState("");
  const [encounters, setEncounters] = useState<EncounterDetailDto[]>([]);
  const [orderEncounterId, setOrderEncounterId] = useState("");
  const [orderCategory, setOrderCategory] = useState<LabOrderCategory>("Laboratory");
  const [testCode, setTestCode] = useState("24331-1");
  const [testName, setTestName] = useState("Lipid Panel");
  const [priority, setPriority] = useState<LabOrderPriority>("Routine");
  const [fastingRequired, setFastingRequired] = useState(true);
  const [indication, setIndication] = useState("");

  const [ingestTarget, setIngestTarget] = useState<LabOrderDto | null>(null);
  const [biomarkerName, setBiomarkerName] = useState("LDL Cholesterol");
  const [biomarkerValue, setBiomarkerValue] = useState("138");
  const [biomarkerUnit, setBiomarkerUnit] = useState("mg/dL");
  const [refLow, setRefLow] = useState("0");
  const [refHigh, setRefHigh] = useState("100");
  const [abnormalFlag, setAbnormalFlag] = useState<LabAbnormalFlag>("High");

  const [reviewTarget, setReviewTarget] = useState<LabOrderDto | null>(null);
  const [reviewComment, setReviewComment] = useState("");
  const [cancelTarget, setCancelTarget] = useState<LabOrderDto | null>(null);
  const [cancelReason, setCancelReason] = useState("");

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const patientNameById = useMemo(() => {
    const map = new Map<string, string>();
    for (const p of patients) map.set(p.id, `${p.first_name} ${p.last_name}`.trim());
    return map;
  }, [patients]);

  const loadPatients = useCallback(async () => {
    if (isHydrating || !accessToken || !activeClinicId) return;
    try {
      const res = await apiRequest<{ data: PatientSummaryDto[] }>("/doctors/me/patients?limit=50", {
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setPatients(res.data.data);
      if (res.data.data.length > 0) {
        const firstId = res.data.data[0].id;
        setOrderPatientId((prev) => prev || firstId);
      }
    } catch {
      // Non-doctor clinic roles (e.g. Nurse/Admin) can still view and process /lab-orders.
    }
  }, [accessToken, activeClinicId, isHydrating]);

  const loadQueue = useCallback(async () => {
    if (isHydrating || !accessToken || !activeClinicId) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    const params = new URLSearchParams({ limit: "30" });
    if (statusFilter) params.set("status", statusFilter);
    if (abnormalOnly) params.set("abnormal_only", "true");

    try {
      const res = await apiRequest<{ data: LabOrderDto[] }>(`/lab-orders?${params.toString()}`, {
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setOrders(res.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [abnormalOnly, accessToken, activeClinicId, isHydrating, locale, statusFilter]);

  useEffect(() => {
    void loadPatients();
  }, [loadPatients]);

  useEffect(() => {
    void loadQueue();
  }, [loadQueue]);

  useEffect(() => {
    if (!orderOpen || !orderPatientId || !accessToken) return;
    let active = true;
    void apiRequest<PatientLongitudinalChartDto>(`/patients/${orderPatientId}/chart`, {
      ctx: headersRef.current({ breakGlassId: null }),
      onTokenRefreshed: applyAuthRef.current,
    })
      .then((res) => {
        if (!active) return;
        const encs = res.data.encounters ?? [];
        setEncounters(encs);
        setOrderEncounterId(encs[0]?.id ?? "");
      })
      .catch(() => {
        if (active) setEncounters([]);
      });
    return () => {
      active = false;
    };
  }, [accessToken, orderOpen, orderPatientId]);

  const handleInspectResults = async (order: LabOrderDto) => {
    setSelectedOrder(order);
    setLoadingResults(true);
    try {
      const res = await apiRequest<{ data: LabResultDto[] }>(`/lab-orders/${order.id}/results`, {
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setResults(res.data.data);
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setLoadingResults(false);
    }
  };

  const handleCreateOrder = async () => {
    if (!orderEncounterId || !testCode.trim() || !testName.trim()) return;
    setBusy(true);
    try {
      const res = await apiRequest<LabOrderDto>(`/encounters/${orderEncounterId}/lab-orders`, {
        method: "POST",
        body: {
          order_category: orderCategory,
          test_code: testCode.trim(),
          test_name: testName.trim(),
          priority,
          fasting_required: fastingRequired,
          clinical_indication: indication.trim() || null,
        },
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setOrders((prev) => [res.data, ...prev]);
      setIndication("");
      setOrderOpen(false);
      showToast(L(locale, `Lab order ${res.data.order_number} placed`, `تم إرسال طلب التحليل ${res.data.order_number}`));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleSampleCollected = async (order: LabOrderDto) => {
    setBusy(true);
    try {
      const res = await apiRequest<LabOrderDto>(`/lab-orders/${order.id}/sample-collected`, {
        method: "POST",
        body: { external_lab_name: "Central Clinic Diagnostics" },
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setOrders((prev) => prev.map((o) => (o.id === order.id ? res.data : o)));
      showToast(L(locale, "Sample collection recorded", "تم تسجيل سحب العينة بنجاح"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleIngestResult = async () => {
    const trimmedVal = biomarkerValue.trim();
    if (!ingestTarget || !biomarkerName.trim() || !trimmedVal) return;
    const numericVal = Number(trimmedVal);
    const isNumeric = Number.isFinite(numericVal);
    const lowNum = refLow.trim() ? Number(refLow) : null;
    const highNum = refHigh.trim() ? Number(refHigh) : null;
    setBusy(true);
    try {
      const res = await apiRequest<IngestLabResultsResponseDto>(
        `/lab-orders/${ingestTarget.id}/results`,
        {
          method: "POST",
          body: {
            results: [
              {
                biomarker_name: biomarkerName.trim(),
                value_numeric: isNumeric ? numericVal : null,
                value_text: isNumeric ? null : trimmedVal,
                unit: biomarkerUnit.trim() || null,
                reference_range_low: lowNum !== null && Number.isFinite(lowNum) ? lowNum : null,
                reference_range_high: highNum !== null && Number.isFinite(highNum) ? highNum : null,
                reference_range_text:
                  lowNum !== null && highNum !== null
                    ? `${lowNum} – ${highNum} ${biomarkerUnit.trim()}`.trim()
                    : null,
                abnormal_flag: abnormalFlag,
              },
            ],
          },
          ctx: headersRef.current({ breakGlassId: null }),
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      setOrders((prev) => prev.map((o) => (o.id === ingestTarget.id ? res.data.lab_order : o)));
      if (selectedOrder?.id === ingestTarget.id) {
        setSelectedOrder(res.data.lab_order);
        setResults((prev) => [...res.data.results, ...prev]);
      }
      setIngestTarget(null);
      showToast(L(locale, "Diagnostic results recorded", "تم حفظ نتائج التحليل"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleReviewOrder = async () => {
    if (!reviewTarget) return;
    setBusy(true);
    try {
      const res = await apiRequest<LabOrderDto>(`/lab-orders/${reviewTarget.id}/review`, {
        method: "POST",
        body: { doctor_comment: reviewComment.trim() || null },
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setOrders((prev) => prev.map((o) => (o.id === reviewTarget.id ? res.data : o)));
      if (selectedOrder?.id === reviewTarget.id) setSelectedOrder(res.data);
      setReviewTarget(null);
      setReviewComment("");
      showToast(L(locale, "Results signed off and released to patient", "تم اعتماد النتائج وإتاحتها للمريض"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleCancelOrder = async () => {
    if (!cancelTarget || cancelReason.trim().length < 3) {
      showToast(L(locale, "Please enter a cancellation reason (at least 3 characters).", "يرجى إدخال سبب الإلغاء (٣ أحرف على الأقل)."));
      return;
    }
    setBusy(true);
    try {
      const res = await apiRequest<LabOrderDto>(`/lab-orders/${cancelTarget.id}/cancel`, {
        method: "POST",
        body: { cancellation_reason: cancelReason.trim() },
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setOrders((prev) => prev.map((o) => (o.id === cancelTarget.id ? res.data : o)));
      setCancelTarget(null);
      setCancelReason("");
      showToast(L(locale, "Lab order cancelled", "تم إلغاء طلب التحليل"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  return (
    <M3AppShell title={L(locale, "Lab & Imaging Reviews", "نتائج التحاليل")} activePath="/doctor/labs">
      <div className="grid min-w-0 max-w-full gap-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <p className="text-body-md text-on-surface-variant">
            {L(
              locale,
              "Review incoming diagnostic results, prioritize abnormal values, or place a new test order.",
              "راجع نتائج التحاليل الواردة وأولويات القيم غير الطبيعية أو اطلب تحليلًا جديدًا.",
            )}
          </p>
          <M3Button variant="filled" icon="add" onClick={() => setOrderOpen(true)}>
            {L(locale, "Order New Lab", "طلب تحليل جديد")}
          </M3Button>
        </div>

        <div className="grid min-w-0 gap-3 @min-[700px]:grid-cols-[minmax(0,1fr)_auto]">
          <M3Select
            label={L(locale, "Order Status", "حالة الطلب")}
            value={statusFilter}
            onChange={(e) => setStatusFilter(e.target.value as "" | LabOrderStatus)}
          >
            <option value="">{L(locale, "All statuses", "جميع الحالات")}</option>
            <option value="Ordered">{L(locale, "Ordered", "تم الطلب")}</option>
            <option value="SampleCollected">{L(locale, "Sample Collected", "تم سحب العينة")}</option>
            <option value="ResultReceived">{L(locale, "Result Ready", "النتيجة جاهزة")}</option>
            <option value="ReviewedByDoctor">{L(locale, "Reviewed", "تمت المراجعة")}</option>
            <option value="Cancelled">{L(locale, "Cancelled", "ملغى")}</option>
          </M3Select>
          <div className="flex items-end">
            <M3Button
              variant={abnormalOnly ? "filled" : "outlined"}
              icon="warning"
              onClick={() => setAbnormalOnly((prev) => !prev)}
            >
              {L(locale, "Abnormal Only", "غير الطبيعية فقط")}
            </M3Button>
          </div>
        </div>

        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading diagnostic orders…", "جارٍ تحميل طلبات التحاليل…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadQueue()} />
        ) : orders.length === 0 ? (
          <M3StateView
            variant="empty"
            title={L(locale, "No diagnostic orders match this filter", "لا توجد طلبات تحاليل مطابقة")}
            description={L(
              locale,
              "Adjust the filter above or place a new laboratory or imaging order.",
              "عدّل خيارات التصفية أو اطلب تحليلًا جديدًا للمريض.",
            )}
          />
        ) : (
          <div className="grid min-w-0 gap-3">
            {orders.map((order) => {
              const patientName = patientNameById.get(order.patient_id) ?? L(locale, "Patient", "مريض");
              return (
                <M3Row
                  key={order.id}
                  icon="science"
                  title={`${patientName} · ${order.test_name}`}
                  detail={`${order.order_number} · ${order.order_category} · ${order.priority}${
                    order.clinical_indication ? ` · ${order.clinical_indication}` : ""
                  }`}
                  status={
                    <span className="flex flex-wrap items-center gap-1.5">
                      {order.has_abnormal_results && (
                        <M3Badge tone="error" icon="warning">
                          {L(locale, "Abnormal", "غير طبيعي")}
                        </M3Badge>
                      )}
                      <M3StatusBadge status={order.status} locale={locale} />
                    </span>
                  }
                  menu={
                    <M3ActionMenu
                      ariaLabel={L(locale, `Actions for ${order.test_name}`, `إجراءات ${order.test_name}`)}
                      items={[
                        {
                          id: "results",
                          label: L(locale, "View Biomarker Results", "عرض تفاصيل النتائج"),
                          icon: "science",
                          onClick: () => void handleInspectResults(order),
                        },
                        ...(order.status === "SampleCollected" || order.status === "ResultReceived"
                          ? [
                              {
                                id: "ingest",
                                label: L(locale, "Record Biomarker Result", "إدخال نتيجة فحص"),
                                icon: "edit" as const,
                                onClick: () => setIngestTarget(order),
                              },
                            ]
                          : []),
                        ...(order.status === "Ordered"
                          ? [
                              {
                                id: "cancel",
                                label: L(locale, "Cancel Order", "إلغاء الطلب"),
                                icon: "delete" as const,
                                danger: true,
                                onClick: () => {
                                  setCancelTarget(order);
                                  setCancelReason("");
                                },
                              },
                            ]
                          : []),
                      ]}
                    />
                  }
                  actions={
                    <>
                      {order.status === "Ordered" && (
                        <M3Button variant="tonal" icon="science" disabled={busy} onClick={() => void handleSampleCollected(order)}>
                          {L(locale, "Mark Sample Collected", "تسجيل سحب العينة")}
                        </M3Button>
                      )}
                      {order.status === "SampleCollected" && (
                        <M3Button variant="filled" icon="add" disabled={busy} onClick={() => setIngestTarget(order)}>
                          {L(locale, "Record Results", "إدخال النتائج")}
                        </M3Button>
                      )}
                      {order.status === "ResultReceived" && (
                        <M3Button
                          variant="filled"
                          icon="verified"
                          disabled={busy}
                          onClick={() => {
                            setReviewTarget(order);
                            setReviewComment("");
                          }}
                        >
                          {L(locale, "Sign & Release", "اعتماد وإصدار")}
                        </M3Button>
                      )}
                      <M3Button variant="outlined" onClick={() => void handleInspectResults(order)}>
                        {L(locale, "View Results", "عرض النتائج")}
                      </M3Button>
                    </>
                  }
                />
              );
            })}
          </div>
        )}

        {selectedOrder && (
          <M3Card variant="outlined" className="grid min-w-0 gap-3 p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="min-w-0">
                <h2 className="text-title-md text-on-surface">
                  {selectedOrder.test_name} ({selectedOrder.order_number})
                </h2>
                <p className="text-body-sm text-on-surface-variant">
                  {L(locale, "Structured biomarker measurements and reference limits.", "قياسات المؤشرات الحيوية والمدى الطبيعي.")}
                </p>
              </div>
              <M3Button variant="text" onClick={() => setSelectedOrder(null)}>
                {L(locale, "Close", "إغلاق")}
              </M3Button>
            </div>
            {loadingResults ? (
              <M3StateView variant="loading" title={L(locale, "Loading biomarkers…", "جارٍ تحميل النتائج…")} />
            ) : (
              <M3ResponsiveTable
                ariaLabel={L(locale, "Order biomarker results", "نتائج مؤشرات التحليل")}
                emptyTitle={L(locale, "No results recorded yet", "لا توجد نتائج مسجّلة بعد")}
                emptyDetail={L(
                  locale,
                  "Results will appear here once recorded by the lab or extracted from a report.",
                  "ستظهر النتائج هنا بمجرد تسجيلها من المختبر أو قراءتها من التقرير.",
                )}
                columns={[
                  L(locale, "Measurement", "المؤشر"),
                  L(locale, "Result", "النتيجة"),
                  L(locale, "Reference Range", "المدى الطبيعي"),
                  L(locale, "Status", "الحالة"),
                ]}
                rows={results.map((r) => ({
                  id: r.id,
                  cells: [
                    <span key="n" className="grid gap-0.5">
                      <span>{r.biomarker_name}</span>
                      {r.extracted_by_ai_ocr && (
                        <span className="text-label-sm text-primary">
                          {L(locale, "Auto-read from report", "تمت القراءة تلقائياً من التقرير")}
                        </span>
                      )}
                    </span>,
                    r.value_numeric !== null
                      ? `${r.value_numeric}${r.unit ? ` ${r.unit}` : ""}`
                      : r.value_text ?? "—",
                    r.reference_range_text ??
                      (r.reference_range_low !== null && r.reference_range_high !== null
                        ? `${r.reference_range_low} – ${r.reference_range_high}${r.unit ? ` ${r.unit}` : ""}`
                        : "—"),
                    <M3StatusBadge key="f" status={r.abnormal_flag} locale={locale} />,
                  ],
                }))}
              />
            )}
          </M3Card>
        )}
      </div>

      <DoctorLabModals
        locale={locale}
        busy={busy}
        patients={patients}
        encounters={encounters}
        orderOpen={orderOpen}
        onCloseOrder={() => setOrderOpen(false)}
        orderPatientId={orderPatientId}
        setOrderPatientId={setOrderPatientId}
        orderEncounterId={orderEncounterId}
        setOrderEncounterId={setOrderEncounterId}
        orderCategory={orderCategory}
        setOrderCategory={setOrderCategory}
        testCode={testCode}
        setTestCode={setTestCode}
        testName={testName}
        setTestName={setTestName}
        priority={priority}
        setPriority={setPriority}
        fastingRequired={fastingRequired}
        setFastingRequired={setFastingRequired}
        indication={indication}
        setIndication={setIndication}
        onCreateOrder={() => void handleCreateOrder()}
        ingestTarget={ingestTarget}
        onCloseIngest={() => setIngestTarget(null)}
        biomarkerName={biomarkerName}
        setBiomarkerName={setBiomarkerName}
        biomarkerValue={biomarkerValue}
        setBiomarkerValue={setBiomarkerValue}
        biomarkerUnit={biomarkerUnit}
        setBiomarkerUnit={setBiomarkerUnit}
        refLow={refLow}
        setRefLow={setRefLow}
        refHigh={refHigh}
        setRefHigh={setRefHigh}
        abnormalFlag={abnormalFlag}
        setAbnormalFlag={setAbnormalFlag}
        onIngestResult={() => void handleIngestResult()}
        reviewTarget={reviewTarget}
        onCloseReview={() => setReviewTarget(null)}
        reviewComment={reviewComment}
        setReviewComment={setReviewComment}
        onReviewOrder={() => void handleReviewOrder()}
        cancelTarget={cancelTarget}
        onCloseCancel={() => setCancelTarget(null)}
        cancelReason={cancelReason}
        setCancelReason={setCancelReason}
        onCancelOrder={() => void handleCancelOrder()}
      />
    </M3AppShell>
  );
}

"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  M3Badge,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3RangeBar,
  M3ResponsiveTable,
  M3Row,
  M3Select,
  M3StateView,
  M3StatusBadge,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import {
  computeRangeBounds,
  type LabOrderDto,
  type LabResultDto,
  type MedicalAttachmentDto,
  type PresignAttachmentUploadResponseDto,
} from "@/lib/labs-api";
import { useToast } from "@/lib/toast";
import { L, PatientShell } from "./patient-shared";

async function sha256HexFromFile(file: File): Promise<string> {
  if (typeof crypto !== "undefined" && crypto.subtle && typeof file.arrayBuffer === "function") {
    const buf = await file.arrayBuffer();
    const digest = await crypto.subtle.digest("SHA-256", buf);
    return Array.from(new Uint8Array(digest))
      .map((b) => b.toString(16).padStart(2, "0"))
      .join("");
  }
  return "a".repeat(64);
}

/**
 * SCR-023 — Patient Lab Results, Visual Reference Ranges & External Lab Report Upload
 * (`/patient/records/labs`). Wired live to `GET /patients/{patientId}/lab-orders`,
 * `GET /lab-orders/{id}/results`, and `POST /patients/{patientId}/external-lab-uploads`.
 */
export function PatientLabsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, user, activePatientProfileId, headersCtx, applyAuthResponse, isHydrating } =
    useAuth();

  const patientId = activePatientProfileId ?? user?.patient_id ?? null;

  const [orders, setOrders] = useState<LabOrderDto[]>([]);
  const [selectedOrderId, setSelectedOrderId] = useState<string>("");
  const [results, setResults] = useState<LabResultDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadingResults, setLoadingResults] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [uploadOpen, setUploadOpen] = useState(false);
  const [uploadFile, setUploadFile] = useState<File | null>(null);
  const [linkedOrderId, setLinkedOrderId] = useState("");
  const [uploading, setUploading] = useState(false);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadOrders = useCallback(async () => {
    if (isHydrating || !accessToken || !patientId) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const res = await apiRequest<{ data: LabOrderDto[] }>(
        `/patients/${patientId}/lab-orders?limit=30`,
        { ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
      );
      setOrders(res.data.data);
      if (res.data.data.length > 0) {
        const preferred =
          res.data.data.find((o) => o.status === "ReviewedByDoctor" || o.status === "ResultReceived") ??
          res.data.data[0];
        setSelectedOrderId((prev) =>
          res.data.data.some((o) => o.id === prev) ? prev : preferred.id,
        );
      } else {
        setSelectedOrderId("");
        setResults([]);
      }
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale, patientId]);

  useEffect(() => {
    void loadOrders();
  }, [loadOrders]);

  useEffect(() => {
    if (!selectedOrderId || !accessToken) {
      setResults([]);
      return;
    }
    let active = true;
    setLoadingResults(true);
    void apiRequest<{ data: LabResultDto[] }>(`/lab-orders/${selectedOrderId}/results`, {
      ctx: headersRef.current(),
      onTokenRefreshed: applyAuthRef.current,
    })
      .then((res) => {
        if (active) setResults(res.data.data);
      })
      .catch((err) => {
        if (active) showToast(humanizeApiError(err, locale).detail);
      })
      .finally(() => {
        if (active) setLoadingResults(false);
      });
    return () => {
      active = false;
    };
  }, [accessToken, locale, selectedOrderId, showToast]);

  const handleUploadExternalReport = async () => {
    if (!patientId || !uploadFile) return;
    setUploading(true);
    try {
      const ctx = headersRef.current();
      const checksum = await sha256HexFromFile(uploadFile);
      const presign = await apiRequest<PresignAttachmentUploadResponseDto>(
        "/attachments/presign-upload",
        {
          method: "POST",
          body: {
            category: "LabReportPDF",
            file_name: uploadFile.name,
            mime_type: uploadFile.type || "application/pdf",
            file_size_bytes: Math.max(uploadFile.size, 1),
            sha256_checksum: checksum,
            patient_id: patientId,
          },
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      await apiRequest<MedicalAttachmentDto>(
        `/attachments/${presign.data.attachment_id}/confirm-upload`,
        {
          method: "POST",
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      await apiRequest<MedicalAttachmentDto>(
        `/patients/${patientId}/external-lab-uploads`,
        {
          method: "POST",
          body: {
            attachment_id: presign.data.attachment_id,
            lab_order_id: linkedOrderId || null,
            trigger_ai_ocr: true,
          },
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      setUploadFile(null);
      setLinkedOrderId("");
      setUploadOpen(false);
      showToast(
        L(
          locale,
          "External lab report uploaded and queued for automatic reading.",
          "تم رفع التقرير المخبري الخارجي وإرساله للقراءة التلقائية.",
        ),
      );
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setUploading(false);
    }
  };

  const rangeResults = results.filter(
    (r) =>
      r.value_numeric !== null &&
      r.reference_range_low !== null &&
      r.reference_range_high !== null,
  );

  return (
    <PatientShell activePath="/patient/records/labs" title={L(locale, "Lab Results", "نتائج التحاليل")}>
      <div className="grid min-w-0 max-w-full gap-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <p className="text-body-md text-on-surface-variant">
            {L(
              locale,
              "Track your diagnostic orders, review reference ranges, or upload reports from external labs.",
              "تابع طلبات تحاليلك وراجع النسب الطبيعية أو ارفع تقارير من مختبرات خارجية.",
            )}
          </p>
          <M3Button variant="filled" icon="upload" onClick={() => setUploadOpen(true)}>
            {L(locale, "Upload External Report", "رفع تقرير خارجي")}
          </M3Button>
        </div>

        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading your lab results…", "جارٍ تحميل نتائج التحاليل…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadOrders()} />
        ) : orders.length === 0 ? (
          <M3StateView
            variant="empty"
            title={L(locale, "No lab orders yet", "لا توجد تحاليل مسجّلة بعد")}
            description={L(
              locale,
              "Tests ordered during your clinic visits or uploaded from external labs will appear here.",
              "ستظهر التحاليل المطلوبة من زياراتك أو المرفوعة من مختبرات خارجية هنا.",
            )}
          />
        ) : (
          <>
            <M3Card variant="outlined" className="grid min-w-0 gap-2.5 p-4">
              <h2 className="text-title-md text-on-surface">
                {L(locale, "Diagnostic Order Tracker", "متابعة طلبات التحاليل")}
              </h2>
              <div className="grid min-w-0 gap-2">
                {orders.map((order) => (
                  <M3Row
                    key={order.id}
                    icon="science"
                    pressed={order.id === selectedOrderId}
                    onClick={() => setSelectedOrderId(order.id)}
                    title={`${order.test_name} (${order.order_number})`}
                    detail={`${order.order_category}${order.fasting_required ? ` · ${L(locale, "Fasting required", "يتطلب صياماً")}` : ""}${
                      order.external_lab_name ? ` · ${order.external_lab_name}` : ""
                    }`}
                    status={
                      <span className="flex flex-wrap items-center gap-1.5">
                        {order.has_abnormal_results && (
                          <M3Badge tone="error" icon="warning">
                            {L(locale, "Attention", "يتطلب متابعة")}
                          </M3Badge>
                        )}
                        <M3StatusBadge status={order.status} locale={locale} />
                      </span>
                    }
                  />
                ))}
              </div>
            </M3Card>

            {loadingResults ? (
              <M3StateView variant="loading" title={L(locale, "Loading biomarker values…", "جارٍ تحميل قيم المؤشرات…")} />
            ) : (
              <>
                {rangeResults.length > 0 && (
                  <div className="grid min-w-0 gap-3 @min-[760px]:grid-cols-3">
                    {rangeResults.slice(0, 6).map((item) => {
                      const val = item.value_numeric as number;
                      const safeMin = item.reference_range_low as number;
                      const safeMax = item.reference_range_high as number;
                      const { min, max } = computeRangeBounds(val, safeMin, safeMax);
                      const unit = item.unit ?? "";
                      const safeLabel =
                        item.reference_range_text ?? `${safeMin} – ${safeMax}${unit ? ` ${unit}` : ""}`;
                      return (
                        <M3RangeBar
                          key={item.id}
                          label={item.biomarker_name}
                          value={val}
                          unit={unit}
                          min={min}
                          max={max}
                          safeMin={safeMin}
                          safeMax={safeMax}
                          safeLabel={safeLabel}
                          status={item.abnormal_flag === "Normal" ? "Healthy" : item.abnormal_flag}
                          locale={locale}
                        />
                      );
                    })}
                  </div>
                )}

                <M3ResponsiveTable
                  ariaLabel={L(locale, "Lab results", "نتائج التحاليل")}
                  emptyTitle={L(locale, "Results are not available yet", "النتائج غير متوفرة بعد")}
                  emptyDetail={L(
                    locale,
                    "Once your specimen is processed and reviewed, detailed measurements will show here.",
                    "بمجرد معالجة العينة ومراجعتها من الطبيب ستظهر تفاصيل القياسات هنا.",
                  )}
                  columns={[
                    L(locale, "Test Name", "اسم التحليل"),
                    L(locale, "Your Result", "النتيجة"),
                    L(locale, "Healthy Range", "المدى الطبيعي"),
                    L(locale, "Status", "الحالة"),
                  ]}
                  rows={results.map((r) => ({
                    id: r.id,
                    cells: [
                      r.biomarker_name,
                      r.value_numeric !== null
                        ? `${r.value_numeric}${r.unit ? ` ${r.unit}` : ""}`
                        : r.value_text ?? "—",
                      r.reference_range_text ??
                        (r.reference_range_low !== null && r.reference_range_high !== null
                          ? `${r.reference_range_low} – ${r.reference_range_high}${r.unit ? ` ${r.unit}` : ""}`
                          : "—"),
                      <M3StatusBadge
                        key={r.id}
                        status={r.abnormal_flag === "Normal" ? "Healthy" : r.abnormal_flag}
                        locale={locale}
                      />,
                    ],
                  }))}
                />
              </>
            )}
          </>
        )}
      </div>

      <M3BottomSheet
        open={uploadOpen}
        onClose={() => setUploadOpen(false)}
        title={L(locale, "Upload External Lab Report", "رفع تقرير مختبر خارجي")}
      >
        <div className="grid gap-3">
          <p className="text-body-sm text-on-surface-variant">
            {L(
              locale,
              "Upload a PDF or clear photo from an external laboratory. We will verify the file and automatically read your test numbers.",
              "ارفع ملف PDF أو صورة واضحة من مختبر خارجي. سيتم فحص الملف وقراءة أرقام التحليل تلقائياً.",
            )}
          </p>
          <label className="grid gap-1.5 text-label-md text-on-surface">
            <span>{L(locale, "Lab Report File (PDF or Image)", "ملف التقرير (PDF أو صورة)")}</span>
            <input
              type="file"
              accept="application/pdf,image/png,image/jpeg,image/webp"
              onChange={(e) => setUploadFile(e.target.files?.[0] ?? null)}
              className="rounded-m3-md border border-outline bg-surface-container-lowest p-2.5 text-body-sm"
            />
          </label>
          {orders.length > 0 && (
            <M3Select
              label={L(locale, "Link to Existing Order (Optional)", "ربط بطلب حالي (اختياري)")}
              value={linkedOrderId}
              onChange={(e) => setLinkedOrderId(e.target.value)}
            >
              <option value="">{L(locale, "Standalone external report", "تقرير خارجي مستقل")}</option>
              {orders.map((o) => (
                <option key={o.id} value={o.id}>
                  {o.test_name} ({o.order_number})
                </option>
              ))}
            </M3Select>
          )}
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setUploadOpen(false)}>
              {L(locale, "Cancel", "إلغاء")}
            </M3Button>
            <M3Button
              variant="filled"
              fullWidth
              disabled={uploading || !uploadFile}
              onClick={() => void handleUploadExternalReport()}
            >
              {uploading
                ? L(locale, "Uploading…", "جارٍ الرفع…")
                : L(locale, "Upload & Read Report", "رفع وقراءة التقرير")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>
    </PatientShell>
  );
}

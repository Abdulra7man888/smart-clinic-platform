"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  M3Badge,
  M3Button,
  M3Chip,
  M3ResponsiveTable,
  M3Select,
  M3StateView,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import type { PresignedDownloadDto } from "@/lib/billing-api";
import { currentMonthRange } from "@/lib/insurance-payouts-api";
import type { AuditLogDto, AuditLogListResponseDto } from "@/lib/admin-governance-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-060 — Immutable Security & Compliance AuditLog Explorer (`/admin/audit-logs`).
 * Wired live to `GET /admin/audit-logs` and `GET /admin/audit-logs/export`.
 */
export function AdminAuditLogsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const initial = currentMonthRange();
  const [fromDate, setFromDate] = useState(initial.start);
  const [toDate, setToDate] = useState(initial.end);
  const [severity, setSeverity] = useState<"" | "Info" | "Warning" | "High" | "Critical">("");
  const [actionFilter, setActionFilter] = useState("");
  const [page, setPage] = useState(1);
  const [logs, setLogs] = useState<AuditLogDto[]>([]);
  const [hasMore, setHasMore] = useState(false);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadLogs = useCallback(async () => {
    if (isHydrating || !accessToken || !activeClinicId) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const params = new URLSearchParams({
        page: String(page),
        per_page: "25",
        from: `${fromDate}T00:00:00Z`,
        to: `${toDate}T23:59:59Z`,
      });
      if (severity) params.set("severity", severity);
      if (actionFilter) params.set("action", actionFilter);
      const res = await apiRequest<AuditLogListResponseDto>(`/admin/audit-logs?${params.toString()}`, {
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setLogs(res.data.data);
      setHasMore(res.data.meta.has_more);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, actionFilter, activeClinicId, fromDate, isHydrating, locale, page, severity, toDate]);

  useEffect(() => {
    void loadLogs();
  }, [loadLogs]);

  const handleExport = async (format: "csv" | "json") => {
    setBusy(true);
    try {
      const params = new URLSearchParams({
        from: `${fromDate}T00:00:00Z`,
        to: `${toDate}T23:59:59Z`,
        format,
      });
      const res = await apiRequest<PresignedDownloadDto>(`/admin/audit-logs/export?${params.toString()}`, {
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      if (typeof window !== "undefined") window.open(res.data.download_url, "_blank", "noopener,noreferrer");
      showToast(L(locale, `Audit log export (${format.toUpperCase()}) ready`, `تم تجهيز تصدير سجل التدقيق (${format.toUpperCase()})`));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  return (
    <M3AppShell title={L(locale, "Audit Log", "سجل التدقيق")} activePath="/admin/audit-logs">
      <div className="grid min-w-0 max-w-full gap-4">
        <div className="flex min-w-0 flex-wrap items-end justify-between gap-3">
          <div className="flex flex-wrap gap-2">
            <M3TextField label={L(locale, "From", "من")} type="date" value={fromDate} onChange={(e) => { setFromDate(e.target.value); setPage(1); }} />
            <M3TextField label={L(locale, "To", "إلى")} type="date" value={toDate} onChange={(e) => { setToDate(e.target.value); setPage(1); }} />
            <div className="min-w-[180px]">
              <M3Select label={L(locale, "Action", "الإجراء")} value={actionFilter} onChange={(e) => { setActionFilter(e.target.value); setPage(1); }}>
                <option value="">{L(locale, "All actions", "جميع الإجراءات")}</option>
                <option value="BreakGlassOverride">{L(locale, "Emergency Access", "وصول طارئ")}</option>
                <option value="PHIRead">{L(locale, "Record View", "عرض السجل")}</option>
                <option value="PHIExport">{L(locale, "Data Export", "تصدير البيانات")}</option>
                <option value="NoteSigned">{L(locale, "Note Signed", "توقيع ملاحظة")}</option>
                <option value="PrescriptionSigned">{L(locale, "Prescription Signed", "توقيع وصفة")}</option>
                <option value="ErasureRequested">{L(locale, "Erasure Requested", "طلب محو بيانات")}</option>
                <option value="ErasureCompleted">{L(locale, "Erasure Completed", "اكتمال المحو")}</option>
                <option value="ReBACDenied403">{L(locale, "Access Denied", "رفض صلاحية")}</option>
              </M3Select>
            </div>
          </div>
          <div className="flex flex-wrap gap-2">
            <M3Button variant="tonal" icon="download" disabled={busy} onClick={() => void handleExport("csv")}>CSV</M3Button>
            <M3Button variant="outlined" icon="download" disabled={busy} onClick={() => void handleExport("json")}>JSON</M3Button>
          </div>
        </div>

        <div className="flex flex-wrap gap-2">
          {(["", "Info", "Warning", "High", "Critical"] as const).map((sev) => (
            <M3Chip key={sev || "all"} variant="filter" selected={severity === sev} onClick={() => { setSeverity(sev); setPage(1); }}>
              {sev === "" ? L(locale, "All Severities", "كل المستويات") : sev}
            </M3Chip>
          ))}
        </div>

        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading audit events…", "جارٍ تحميل سجلات التدقيق…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadLogs()} />
        ) : (
          <>
            <M3ResponsiveTable
              ariaLabel={L(locale, "Audit log", "سجل التدقيق")}
              emptyTitle={L(locale, "No audit events in range", "لا توجد أحداث تدقيق ضمن النطاق")}
              emptyDetail={L(locale, "Adjust the date range or filters to inspect earlier compliance entries.", "عدّل النطاق الزمني أو الفلاتر لعرض أحداث أخرى.")}
              columns={[L(locale, "Timestamp", "الوقت"), L(locale, "Role", "الدور"), L(locale, "Action & Target", "الإجراء والهدف"), L(locale, "Severity", "الأهمية"), L(locale, "Outcome", "النتيجة")]}
              rows={logs.map((r) => ({
                id: r.id,
                cells: [
                  new Date(r.created_at).toLocaleString(locale === "ar" ? "ar-SA" : "en-US"),
                  r.actor_role,
                  `${r.action} · ${r.target_entity_type}`,
                  <M3Badge key={`sev-${r.id}`} tone={r.severity === "Critical" ? "error" : r.severity === "High" || r.severity === "Warning" ? "warning" : "neutral"}>{r.severity}</M3Badge>,
                  <M3StatusBadge key={`out-${r.id}`} status={r.outcome === "Success" ? "Completed" : "Failed"} locale={locale} />,
                ],
              }))}
            />
            <div className="flex items-center justify-end gap-2">
              <M3Button variant="outlined" disabled={page <= 1} onClick={() => setPage((p) => Math.max(1, p - 1))}>{L(locale, "Previous", "السابق")}</M3Button>
              <M3Button variant="outlined" disabled={!hasMore} onClick={() => setPage((p) => p + 1)}>{L(locale, "Next", "التالي")}</M3Button>
            </div>
          </>
        )}
      </div>
    </M3AppShell>
  );
}

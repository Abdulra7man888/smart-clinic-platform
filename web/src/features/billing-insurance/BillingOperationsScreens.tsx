"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  M3ActionMenu,
  M3Badge,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3Dialog,
  M3ResponsiveTable,
  M3Row,
  M3Select,
  M3StateView,
  M3StatsGrid,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import {
  formatMoney,
  makeIdempotencyKey,
  type PresignedDownloadDto,
} from "@/lib/billing-api";
import {
  currentMonthRange,
  type DoctorPayoutDto,
  type DoctorPayoutListResponseDto,
  type VatLedgerReportDto,
} from "@/lib/insurance-payouts-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

export { BillingPricingScreen } from "./BillingPricingScreen";
export { BillingRefundsScreen } from "./BillingRefundsScreen";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

interface DoctorOption {
  id: string;
  full_name: string;
  full_name_ar?: string | null;
}

/**
 * SCR-053 — ZATCA VAT Ledger, Accounting Export & Consultant Doctor Payouts (`/billing/reports`).
 * Wired live to `GET /billing/reports/vat-ledger`, `GET /billing/reports/vat-export`,
 * `GET/POST /doctor-payouts`, `POST .../approve`, `POST .../mark-transferred`, and `GET .../statement-url`.
 */
export function BillingReportsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const initialRange = currentMonthRange();
  const [periodStart, setPeriodStart] = useState(initialRange.start);
  const [periodEnd, setPeriodEnd] = useState(initialRange.end);
  const [vatReport, setVatReport] = useState<VatLedgerReportDto | null>(null);
  const [payouts, setPayouts] = useState<DoctorPayoutDto[]>([]);
  const [doctors, setDoctors] = useState<DoctorOption[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  // Generate payout batch sheet
  const [genOpen, setGenOpen] = useState(false);
  const [genDoctorId, setGenDoctorId] = useState("");
  const [genStart, setGenStart] = useState(initialRange.start);
  const [genEnd, setGenEnd] = useState(initialRange.end);

  // Mark transferred dialog
  const [transferTarget, setTransferTarget] = useState<DoctorPayoutDto | null>(null);
  const [bankRef, setBankRef] = useState("");

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadData = useCallback(async () => {
    if (isHydrating || !accessToken) {
      setLoading(false);
      return;
    }
    if (periodEnd < periodStart) {
      setError(L(locale, "End date must be on or after start date.", "يجب أن يكون تاريخ النهاية بعد تاريخ البداية أو مساوياً له."));
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const ctx = headersRef.current();
      const [vatRes, payRes, docRes] = await Promise.all([
        apiRequest<VatLedgerReportDto>(
          `/billing/reports/vat-ledger?period_start=${encodeURIComponent(periodStart)}&period_end=${encodeURIComponent(periodEnd)}`,
          { ctx, onTokenRefreshed: applyAuthRef.current },
        ),
        apiRequest<DoctorPayoutListResponseDto>("/doctor-payouts?page=1&per_page=50", {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }),
        apiRequest<{ data: DoctorOption[] }>("/discovery/doctors?limit=100", {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }).catch(() => ({ data: { data: [] as DoctorOption[] } })),
      ]);
      setVatReport(vatRes.data);
      setPayouts(payRes.data.data);
      setDoctors(docRes.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale, periodEnd, periodStart]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const handleExportVat = async (format: "csv" | "pdf") => {
    setBusy(true);
    try {
      const res = await apiRequest<PresignedDownloadDto>(
        `/billing/reports/vat-export?period_start=${encodeURIComponent(periodStart)}&period_end=${encodeURIComponent(periodEnd)}&format=${format}`,
        { ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
      );
      if (typeof window !== "undefined") window.open(res.data.download_url, "_blank", "noopener,noreferrer");
      showToast(L(locale, `Exported VAT ledger (${format.toUpperCase()})`, `تم تصدير تقرير الضريبة (${format.toUpperCase()})`));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleGeneratePayout = async () => {
    if (!genDoctorId.trim()) return;
    setBusy(true);
    try {
      const res = await apiRequest<DoctorPayoutDto>("/doctor-payouts", {
        method: "POST",
        body: {
          doctor_id: genDoctorId.trim(),
          period_start_date: genStart,
          period_end_date: genEnd,
        },
        ctx: { ...headersRef.current(), idempotencyKey: makeIdempotencyKey(`payout-${genDoctorId}`) },
        onTokenRefreshed: applyAuthRef.current,
      });
      setGenOpen(false);
      setGenDoctorId("");
      showToast(L(locale, `Generated payout batch ${res.data.payout_batch_number}`, `تم إنشاء كشف المستحقات ${res.data.payout_batch_number}`));
      await loadData();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleApprove = async (p: DoctorPayoutDto) => {
    setBusy(true);
    try {
      await apiRequest<DoctorPayoutDto>(`/doctor-payouts/${p.id}/approve`, {
        method: "POST",
        ctx: { ...headersRef.current(), idempotencyKey: makeIdempotencyKey(`approve-${p.id}`) },
        onTokenRefreshed: applyAuthRef.current,
      });
      showToast(L(locale, `Approved ${p.payout_batch_number}`, `تم اعتماد ${p.payout_batch_number}`));
      await loadData();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleMarkTransferred = async () => {
    if (!transferTarget || bankRef.trim().length < 3) return;
    setBusy(true);
    try {
      await apiRequest<DoctorPayoutDto>(`/doctor-payouts/${transferTarget.id}/mark-transferred`, {
        method: "POST",
        body: { bank_transfer_reference: bankRef.trim() },
        ctx: { ...headersRef.current(), idempotencyKey: makeIdempotencyKey(`xfer-${transferTarget.id}`) },
        onTokenRefreshed: applyAuthRef.current,
      });
      setTransferTarget(null);
      setBankRef("");
      showToast(L(locale, "Bank transfer recorded", "تم توثيق التحويل البنكي"));
      await loadData();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleDownloadStatement = async (p: DoctorPayoutDto) => {
    try {
      const res = await apiRequest<PresignedDownloadDto>(`/doctor-payouts/${p.id}/statement-url`, {
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      if (typeof window !== "undefined") window.open(res.data.download_url, "_blank", "noopener,noreferrer");
      showToast(L(locale, `Opened statement ${p.payout_batch_number}`, `تم فتح كشف ${p.payout_batch_number}`));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    }
  };

  return (
    <M3AppShell title={L(locale, "VAT & Payouts", "الضريبة والمستحقات")} activePath="/billing/reports">
      <div className="grid min-w-0 max-w-full gap-4">
        <div className="flex flex-wrap items-end justify-between gap-2">
          <div className="flex flex-wrap gap-2">
            <M3TextField label={L(locale, "From", "من")} type="date" value={periodStart} onChange={(e) => setPeriodStart(e.target.value)} />
            <M3TextField label={L(locale, "To", "إلى")} type="date" value={periodEnd} onChange={(e) => setPeriodEnd(e.target.value)} />
          </div>
          <M3Button variant="filled" icon="add" onClick={() => { if (!genDoctorId && doctors[0]) setGenDoctorId(doctors[0].id); setGenOpen(true); }}>
            {L(locale, "Generate Payout Batch", "إنشاء كشف مستحقات")}
          </M3Button>
        </div>

        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading VAT ledger & payouts…", "جارٍ تحميل تقارير الضريبة والمستحقات…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadData()} />
        ) : (
          <>
            <M3StatsGrid
              items={[
                { label: L(locale, "Citizen Exempt (0%)", "خدمات معفاة للمواطنين (٠٪)"), value: formatMoney(vatReport?.exempt_healthcare_total ?? 0, vatReport?.currency), detail: L(locale, "Zero-rated healthcare", "رعاية صحية معفاة"), tone: "success" },
                { label: L(locale, "Standard 15% Taxable", "الخاضع للضريبة ١٥٪"), value: formatMoney(vatReport?.taxable_15_subtotal ?? 0, vatReport?.currency), detail: `${L(locale, "VAT Collected:", "الضريبة المحصلة:")} ${formatMoney(vatReport?.vat_15_collected ?? 0, vatReport?.currency)}`, tone: "primary" },
                { label: L(locale, "Credit Notes", "الإشعارات الدائنة"), value: formatMoney(vatReport?.credit_notes_total ?? 0, vatReport?.currency), detail: `${L(locale, "Net VAT Payable:", "صافي الضريبة المستحقة:")} ${formatMoney(vatReport?.net_vat_payable ?? 0, vatReport?.currency)}`, tone: "warning" },
                { label: L(locale, "Tax Cleared", "فواتير معتمدة"), value: vatReport?.zatca_cleared_count ?? 0, detail: L(locale, `Pending ${vatReport?.zatca_pending_count ?? 0} · Rejected ${vatReport?.zatca_rejected_count ?? 0}`, `معلقة ${vatReport?.zatca_pending_count ?? 0} · مرفوضة ${vatReport?.zatca_rejected_count ?? 0}`) },
              ]}
            />

            <M3Card variant="outlined" title={L(locale, "Exportable Financial Ledgers", "كشوفات قابلة للتصدير")} aside={<M3Badge tone="primary">{L(locale, "Tax Ready", "جاهز للضريبة")}</M3Badge>}>
              <div className="grid gap-2.5">
                <M3Row
                  icon="download"
                  title={L(locale, `VAT Return Summary (${periodStart} → ${periodEnd})`, `ملخص الإقرار الضريبي (${periodStart} ← ${periodEnd})`)}
                  detail={L(locale, "Includes 0% Saudi citizen exempt & 15% standard invoices plus credit notes", "يشمل الفواتير المعفاة والخاضعة للضريبة والإشعارات الدائنة")}
                  actions={
                    <div className="flex flex-wrap gap-1.5">
                      <M3Button variant="tonal" icon="download" disabled={busy} onClick={() => void handleExportVat("csv")}>CSV</M3Button>
                      <M3Button variant="outlined" icon="download" disabled={busy} onClick={() => void handleExportVat("pdf")}>PDF</M3Button>
                    </div>
                  }
                />
              </div>
            </M3Card>

            <M3ResponsiveTable
              ariaLabel={L(locale, "Consultant payout batches", "كشوف مستحقات الاستشاريين")}
              emptyTitle={L(locale, "No consultant payout batches yet", "لا توجد كشوف مستحقات بعد")}
              emptyDetail={L(locale, "Generate a settlement batch for Commission or Hybrid consultants.", "أنشئ كشف تسوية للاستشاريين بنظام النسبة أو المختلط.")}
              columns={[L(locale, "Batch #", "رقم الكشف"), L(locale, "Period", "الفترة"), L(locale, "Visits", "الزيارات"), L(locale, "Net Payout", "صافي المستحق"), L(locale, "Status", "الحالة"), L(locale, "Actions", "إجراءات")]}
              rows={payouts.map((p) => ({
                id: p.id,
                cells: [
                  p.payout_batch_number,
                  `${p.period_start_date} → ${p.period_end_date}`,
                  String(p.completed_encounters_count),
                  `${formatMoney(p.doctor_net_payout, p.currency)} (${p.commission_rate_percent}%)`,
                  <M3StatusBadge key={`st-${p.id}`} status={p.status === "Transferred" ? "Paid" : p.status} locale={locale} />,
                  <M3ActionMenu
                    key={`act-${p.id}`}
                    ariaLabel={L(locale, `Actions for ${p.payout_batch_number}`, `إجراءات ${p.payout_batch_number}`)}
                    items={[
                      ...(p.status === "Draft" || p.status === "PendingApproval"
                        ? [{ id: "approve", label: L(locale, "Approve Payout", "اعتماد الكشف"), icon: "check_circle" as const, onClick: () => void handleApprove(p) }]
                        : []),
                      ...(p.status === "Approved"
                        ? [{ id: "transfer", label: L(locale, "Mark Bank Transferred", "تسجيل التحويل البنكي"), icon: "payments" as const, onClick: () => { setTransferTarget(p); setBankRef(""); } }]
                        : []),
                      { id: "pdf", label: L(locale, "Download Statement PDF", "تحميل الكشف PDF"), icon: "download" as const, onClick: () => void handleDownloadStatement(p) },
                    ]}
                  />,
                ],
              }))}
            />
          </>
        )}
      </div>

      <M3BottomSheet open={genOpen} onClose={() => setGenOpen(false)} title={L(locale, "Generate Consultant Payout Batch", "إنشاء كشف مستحقات استشاري")}>
        <div className="grid gap-3">
          {doctors.length > 0 ? (
            <M3Select label={L(locale, "Consultant Doctor", "الطبيب الاستشاري")} value={genDoctorId} onChange={(e) => setGenDoctorId(e.target.value)}>
              <option value="">{L(locale, "Select consultant…", "اختر الطبيب…")}</option>
              {doctors.map((d) => (
                <option key={d.id} value={d.id}>{locale === "ar" && d.full_name_ar ? d.full_name_ar : d.full_name}</option>
              ))}
            </M3Select>
          ) : (
            <M3TextField label={L(locale, "Consultant Doctor ID", "معرّف الطبيب الاستشاري")} value={genDoctorId} onChange={(e) => setGenDoctorId(e.target.value)} placeholder="019..." />
          )}
          <div className="grid grid-cols-2 gap-2">
            <M3TextField label={L(locale, "Period Start", "بداية الفترة")} type="date" value={genStart} onChange={(e) => setGenStart(e.target.value)} />
            <M3TextField label={L(locale, "Period End", "نهاية الفترة")} type="date" value={genEnd} onChange={(e) => setGenEnd(e.target.value)} />
          </div>
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setGenOpen(false)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button variant="filled" fullWidth disabled={busy || !genDoctorId.trim() || genEnd < genStart} onClick={() => void handleGeneratePayout()}>{L(locale, "Generate Batch", "إنشاء الكشف")}</M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3Dialog open={transferTarget !== null} onClose={() => setTransferTarget(null)} icon="payments" title={L(locale, "Record Bank Transfer", "توثيق التحويل البنكي")} confirmLabel={busy ? L(locale, "Saving…", "جارٍ الحفظ…") : L(locale, "Confirm Transfer", "تأكيد التحويل")} cancelLabel={L(locale, "Cancel", "إلغاء")} onConfirm={() => void handleMarkTransferred()}>
        <div className="grid gap-3">
          <p>{L(locale, `Mark ${transferTarget?.payout_batch_number ?? ""} as transferred to the consultant's bank account.`, `توثيق تحويل الكشف ${transferTarget?.payout_batch_number ?? ""} إلى حساب الطبيب البنكي.`)}</p>
          <M3TextField label={L(locale, "Bank Transfer Reference", "رقم مرجع التحويل البنكي")} value={bankRef} onChange={(e) => setBankRef(e.target.value)} placeholder="SARIE-2026-88412" />
        </div>
      </M3Dialog>
    </M3AppShell>
  );
}

"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  M3ActionMenu,
  M3BottomSheet,
  M3Button,
  M3Dialog,
  M3ResponsiveTable,
  M3Select,
  M3StateView,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import {
  formatMoney,
  makeIdempotencyKey,
  type InvoiceDto,
  type InvoiceListResponseDto,
  type PresignedDownloadDto,
} from "@/lib/billing-api";
import type {
  InsuranceClaimDto,
  InsuranceClaimListResponseDto,
  InsurancePolicyDto,
  InsurancePolicyListResponseDto,
} from "@/lib/insurance-payouts-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-052 — Insurance Claims Queue, Adjudication, Appeals & Patient Rebilling (`/billing/claims`).
 * Wired live to `GET/POST /insurance-claims`, `POST .../adjudicate`, `POST .../appeal`,
 * `POST .../rebill-patient`, and `GET .../eob-url`.
 */
export function BillingClaimsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [claims, setClaims] = useState<InsuranceClaimDto[]>([]);
  const [invoices, setInvoices] = useState<InvoiceDto[]>([]);
  const [policies, setPolicies] = useState<InsurancePolicyDto[]>([]);
  const [statusFilter, setStatusFilter] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  // Submit new claim
  const [submitOpen, setSubmitOpen] = useState(false);
  const [selInvoiceId, setSelInvoiceId] = useState("");
  const [selPolicyId, setSelPolicyId] = useState("");
  const [cptInput, setCptInput] = useState("99213");
  const [icdInput, setIcdInput] = useState("I10");
  const [claimAmt, setClaimAmt] = useState("200");

  // Adjudicate sheet
  const [adjTarget, setAdjTarget] = useState<InsuranceClaimDto | null>(null);
  const [adjStatus, setAdjStatus] = useState<"Approved" | "Denied">("Approved");
  const [adjApprovedAmt, setAdjApprovedAmt] = useState("");
  const [adjDenialReason, setAdjDenialReason] = useState("");

  // Appeal sheet
  const [appealTarget, setAppealTarget] = useState<InsuranceClaimDto | null>(null);
  const [appealNote, setAppealNote] = useState("");

  // Rebill dialog
  const [rebillTarget, setRebillTarget] = useState<InsuranceClaimDto | null>(null);
  const [rebillAmt, setRebillAmt] = useState("");

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadData = useCallback(async () => {
    if (isHydrating || !accessToken) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const ctx = headersRef.current();
      const q = statusFilter ? `&status=${encodeURIComponent(statusFilter)}` : "";
      const [clRes, invRes, polRes] = await Promise.all([
        apiRequest<InsuranceClaimListResponseDto>(`/insurance-claims?page=1&per_page=50${q}`, {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }),
        apiRequest<InvoiceListResponseDto>("/invoices?page=1&per_page=50", {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }).catch(() => ({ data: { data: [] as InvoiceDto[], meta: { has_more: false } } })),
        apiRequest<InsurancePolicyListResponseDto>("/insurance-policies/queue?page=1&per_page=50", {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }).catch(() => ({ data: { data: [] as InsurancePolicyDto[], meta: { has_more: false } } })),
      ]);
      setClaims(clRes.data.data);
      setInvoices(invRes.data.data.filter((i) => i.status === "Issued" || i.status === "PartiallyPaid"));
      setPolicies(polRes.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale, statusFilter]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const handleSubmitClaim = async () => {
    if (!selInvoiceId || !selPolicyId || Number(claimAmt) <= 0) return;
    setBusy(true);
    try {
      const res = await apiRequest<InsuranceClaimDto>("/insurance-claims", {
        method: "POST",
        body: {
          invoice_id: selInvoiceId,
          insurance_policy_id: selPolicyId,
          cpt_codes: cptInput.split(",").map((s) => s.trim()).filter(Boolean),
          icd10_codes: icdInput.split(",").map((s) => s.trim()).filter(Boolean),
          claimed_amount: Number(claimAmt),
        },
        ctx: { ...headersRef.current(), idempotencyKey: makeIdempotencyKey(`claim-${selInvoiceId}`) },
        onTokenRefreshed: applyAuthRef.current,
      });
      setSubmitOpen(false);
      showToast(L(locale, `Submitted claim ${res.data.claim_number}`, `تم إرسال المطالبة ${res.data.claim_number}`));
      await loadData();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleAdjudicate = async () => {
    if (!adjTarget) return;
    setBusy(true);
    try {
      await apiRequest<InsuranceClaimDto>(`/insurance-claims/${adjTarget.id}/adjudicate`, {
        method: "POST",
        body: {
          status: adjStatus,
          approved_amount: adjStatus === "Approved" ? Number(adjApprovedAmt) : 0,
          denial_reason_code: adjStatus === "Denied" ? "CODING_REVIEW" : null,
          denial_reason_text: adjStatus === "Denied" ? adjDenialReason.trim() : null,
        },
        ctx: { ...headersRef.current(), idempotencyKey: makeIdempotencyKey(`adj-${adjTarget.id}`) },
        onTokenRefreshed: applyAuthRef.current,
      });
      setAdjTarget(null);
      showToast(L(locale, "Claim adjudication recorded", "تم تسجيل نتيجة قرار شركة التأمين"));
      await loadData();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleAppeal = async () => {
    if (!appealTarget || appealNote.trim().length < 5) return;
    setBusy(true);
    try {
      await apiRequest<InsuranceClaimDto>(`/insurance-claims/${appealTarget.id}/appeal`, {
        method: "POST",
        body: { appeal_notes: appealNote.trim() },
        ctx: { ...headersRef.current(), idempotencyKey: makeIdempotencyKey(`appeal-${appealTarget.id}`) },
        onTokenRefreshed: applyAuthRef.current,
      });
      setAppealTarget(null);
      showToast(L(locale, "Claim appeal submitted", "تم تقديم الاعتراض على المطالبة"));
      await loadData();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleRebill = async () => {
    if (!rebillTarget || Number(rebillAmt) <= 0) return;
    setBusy(true);
    try {
      await apiRequest<InsuranceClaimDto>(`/insurance-claims/${rebillTarget.id}/rebill-patient`, {
        method: "POST",
        body: { transfer_amount: Number(rebillAmt), notify_patient: true },
        ctx: { ...headersRef.current(), idempotencyKey: makeIdempotencyKey(`rebill-${rebillTarget.id}`) },
        onTokenRefreshed: applyAuthRef.current,
      });
      setRebillTarget(null);
      showToast(L(locale, "Uncovered balance transferred to patient invoice", "تم تحويل الرصيد غير المغطى إلى فاتورة المريض"));
      await loadData();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleDownloadEob = async (c: InsuranceClaimDto) => {
    try {
      const res = await apiRequest<PresignedDownloadDto>(`/insurance-claims/${c.id}/eob-url`, {
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      if (typeof window !== "undefined") window.open(res.data.download_url, "_blank", "noopener,noreferrer");
      showToast(L(locale, `Opened benefit statement for ${c.claim_number}`, `تم فتح كشف منافع المطالبة ${c.claim_number}`));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    }
  };

  const selectedInvoice = invoices.find((i) => i.id === selInvoiceId) ?? null;
  const matchingPolicies = selectedInvoice
    ? policies.filter((p) => p.patient_id === selectedInvoice.patient_id)
    : policies;
  const selectablePolicies = matchingPolicies.length > 0 ? matchingPolicies : policies;

  const selectInvoice = (invoiceId: string) => {
    setSelInvoiceId(invoiceId);
    const inv = invoices.find((i) => i.id === invoiceId);
    if (inv) {
      const unpaid = Math.max(0, inv.total_amount - inv.amount_paid);
      setClaimAmt(unpaid.toFixed(2));
      const patPol = policies.find((p) => p.patient_id === inv.patient_id);
      if (patPol) setSelPolicyId(patPol.id);
    }
  };

  return (
    <M3AppShell title={L(locale, "Claims Queue", "قائمة المطالبات")} activePath="/billing/claims">
      <div className="grid min-w-0 max-w-full gap-4">
        <div className="flex flex-wrap items-end justify-between gap-2">
          <M3Button variant="filled" icon="add" onClick={() => { if (invoices[0]) selectInvoice(invoices[0].id); else setSelPolicyId(policies[0]?.id ?? ""); setSubmitOpen(true); }}>
            {L(locale, "Submit Claim", "تقديم مطالبة")}
          </M3Button>
          <div className="min-w-[180px]">
            <M3Select label={L(locale, "Filter Status", "تصفية الحالة")} value={statusFilter} onChange={(e) => setStatusFilter(e.target.value)}>
              <option value="">{L(locale, "All claims", "جميع المطالبات")}</option>
              <option value="Submitted">{L(locale, "Submitted", "مرسلة")}</option>
              <option value="Approved">{L(locale, "Approved", "موافق عليها")}</option>
              <option value="Denied">{L(locale, "Denied", "مرفوضة")}</option>
              <option value="Appealed">{L(locale, "Appealed", "تحت الاعتراض")}</option>
            </M3Select>
          </div>
        </div>

        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading insurance claims…", "جارٍ تحميل المطالبات…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadData()} />
        ) : (
          <M3ResponsiveTable
            ariaLabel={L(locale, "Claims queue", "قائمة المطالبات")}
            emptyTitle={L(locale, "No insurance claims yet", "لا توجد مطالبات تأمينية بعد")}
            emptyDetail={L(locale, "Submitted procedure and diagnosis claims will appear here.", "ستظهر هنا مطالبات التأمين المقدمة لمرضى العيادة.")}
            columns={[L(locale, "Claim #", "رقم المطالبة"), L(locale, "Codes", "الرموز"), L(locale, "Claimed / Approved", "المطالب به / المعتمد"), L(locale, "Status", "الحالة"), L(locale, "Actions", "إجراءات")]}
            rows={claims.map((c) => {
              const uncovered = Math.max(0, c.claimed_amount - (c.approved_amount ?? 0) - c.patient_balance_transferred);
              return {
                id: c.id,
                cells: [
                  c.claim_number,
                  `${c.cpt_codes.join(", ")} · ${c.icd10_codes.join(", ")}`,
                  `${formatMoney(c.claimed_amount)}${c.approved_amount !== null ? ` / ${formatMoney(c.approved_amount)}` : ""}`,
                  <M3StatusBadge key={`st-${c.id}`} status={c.status === "Approved" ? "Paid" : c.status === "Denied" ? "Failed" : "Pending"} locale={locale} />,
                  <M3ActionMenu
                    key={`act-${c.id}`}
                    ariaLabel={L(locale, `Actions for ${c.claim_number}`, `إجراءات ${c.claim_number}`)}
                    items={[
                      ...(c.status === "Submitted" || c.status === "Appealed"
                        ? [{ id: "adj", label: L(locale, "Record Adjudication", "تسجيل قرار التأمين"), icon: "check_circle" as const, onClick: () => { setAdjTarget(c); setAdjStatus("Approved"); setAdjApprovedAmt(c.claimed_amount.toFixed(2)); setAdjDenialReason(""); } }]
                        : []),
                      ...(c.status === "Denied"
                        ? [{ id: "appeal", label: L(locale, "Appeal Denial", "تقديم اعتراض"), icon: "edit" as const, onClick: () => { setAppealTarget(c); setAppealNote("Attached signed consultation documentation and diagnosis justification"); } }]
                        : []),
                      ...((c.status === "Denied" || c.status === "Approved") && uncovered > 0.01
                        ? [{ id: "rebill", label: L(locale, "Rebill Uncovered to Patient", "تحويل المتبقي للمريض"), icon: "receipt" as const, onClick: () => { setRebillTarget(c); setRebillAmt(uncovered.toFixed(2)); } }]
                        : []),
                      { id: "eob", label: L(locale, "Benefit Statement (PDF)", "كشف المنافع PDF"), icon: "download" as const, onClick: () => void handleDownloadEob(c) },
                    ]}
                  />,
                ],
              };
            })}
          />
        )}
      </div>

      <M3BottomSheet open={submitOpen} onClose={() => setSubmitOpen(false)} title={L(locale, "Submit Insurance Claim", "تقديم مطالبة تأمينية")}>
        <div className="grid gap-3">
          <M3Select label={L(locale, "Invoice", "الفاتورة")} value={selInvoiceId} onChange={(e) => selectInvoice(e.target.value)}>
            <option value="">{L(locale, "Select invoice…", "اختر الفاتورة…")}</option>
            {invoices.map((i) => <option key={i.id} value={i.id}>{i.invoice_number} ({formatMoney(Math.max(0, i.total_amount - i.amount_paid), i.currency)})</option>)}
          </M3Select>
          <M3Select label={L(locale, "Active Policy", "وثيقة التأمين النشطة")} value={selPolicyId} onChange={(e) => setSelPolicyId(e.target.value)}>
            <option value="">{L(locale, "Select policy…", "اختر الوثيقة…")}</option>
            {selectablePolicies.map((p) => <option key={p.id} value={p.id}>{p.insurer_name} ({p.policy_number_masked ?? "****"})</option>)}
          </M3Select>
          <div className="grid grid-cols-2 gap-2">
            <M3TextField label={L(locale, "Procedure Codes", "رموز الإجراءات")} value={cptInput} onChange={(e) => setCptInput(e.target.value)} />
            <M3TextField label={L(locale, "Diagnosis Codes", "رموز التشخيص")} value={icdInput} onChange={(e) => setIcdInput(e.target.value)} />
          </div>
          <M3TextField label={L(locale, "Claimed Amount (SAR)", "المبلغ المطالب به (ر.س)")} type="number" min={1} value={claimAmt} onChange={(e) => setClaimAmt(e.target.value)} />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setSubmitOpen(false)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button variant="filled" fullWidth disabled={busy || !selInvoiceId || !selPolicyId || Number(claimAmt) <= 0} onClick={() => void handleSubmitClaim()}>{L(locale, "Submit", "إرسال")}</M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3BottomSheet open={adjTarget !== null} onClose={() => setAdjTarget(null)} title={L(locale, `Adjudicate ${adjTarget?.claim_number ?? ""}`, `قرار التأمين لـ ${adjTarget?.claim_number ?? ""}`)}>
        <div className="grid gap-3">
          <M3Select label={L(locale, "Decision", "القرار")} value={adjStatus} onChange={(e) => setAdjStatus(e.target.value as "Approved" | "Denied")}>
            <option value="Approved">{L(locale, "Approved (Record Remittance)", "موافقة وتسجيل التحويل")}</option>
            <option value="Denied">{L(locale, "Denied", "مرفوضة")}</option>
          </M3Select>
          {adjStatus === "Approved" ? (
            <M3TextField label={L(locale, "Approved Amount (SAR)", "المبلغ المعتمد (ر.س)")} type="number" min={0} value={adjApprovedAmt} onChange={(e) => setAdjApprovedAmt(e.target.value)} />
          ) : (
            <M3TextField label={L(locale, "Denial Reason", "سبب الرفض")} value={adjDenialReason} onChange={(e) => setAdjDenialReason(e.target.value)} />
          )}
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setAdjTarget(null)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button variant="filled" fullWidth disabled={busy || (adjStatus === "Denied" && adjDenialReason.trim().length < 3)} onClick={() => void handleAdjudicate()}>{L(locale, "Save Decision", "حفظ القرار")}</M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3BottomSheet open={appealTarget !== null} onClose={() => setAppealTarget(null)} title={L(locale, `Appeal ${appealTarget?.claim_number ?? ""}`, `الاعتراض على ${appealTarget?.claim_number ?? ""}`)}>
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Appeal Notes & Clinical Justification", "ملاحظات الاعتراض والمبررات السريرية")} value={appealNote} onChange={(e) => setAppealNote(e.target.value)} />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setAppealTarget(null)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button variant="filled" fullWidth disabled={busy || appealNote.trim().length < 5} onClick={() => void handleAppeal()}>{L(locale, "Submit Appeal", "إرسال الاعتراض")}</M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3Dialog open={rebillTarget !== null} onClose={() => setRebillTarget(null)} icon="receipt" title={L(locale, "Transfer Uncovered Balance to Patient?", "تحويل الرصيد المتبقي إلى المريض؟")} confirmLabel={busy ? L(locale, "Transferring…", "جارٍ التحويل…") : L(locale, "Rebill Patient", "تأكيد التحويل")} cancelLabel={L(locale, "Cancel", "إلغاء")} onConfirm={() => void handleRebill()}>
        <div className="grid gap-3">
          <p>{L(locale, "Transfer the uncovered insurance balance to the patient's invoice and send a payment notification.", "سيتم تحويل الرصيد غير المغطى إلى فاتورة المريض وإرسال إشعار بالدفع.")}</p>
          <M3TextField label={L(locale, "Transfer Amount (SAR)", "المبلغ المحوّل (ر.س)")} type="number" min={0.01} value={rebillAmt} onChange={(e) => setRebillAmt(e.target.value)} />
        </div>
      </M3Dialog>
    </M3AppShell>
  );
}

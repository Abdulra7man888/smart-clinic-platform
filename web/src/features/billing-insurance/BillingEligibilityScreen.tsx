"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  M3BottomSheet,
  M3Button,
  M3Card,
  M3ResponsiveTable,
  M3Select,
  M3StateView,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import type {
  InsurancePolicyDto,
  InsurancePolicyListResponseDto,
} from "@/lib/insurance-payouts-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-051 — Insurance Eligibility Verification Queue (`/billing/eligibility`).
 * Wired live to `GET /insurance-policies/queue` and `POST /insurance-policies/{id}/verify-eligibility`.
 */
export function BillingEligibilityScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [policies, setPolicies] = useState<InsurancePolicyDto[]>([]);
  const [statusFilter, setStatusFilter] = useState<string>("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [overrideTarget, setOverrideTarget] = useState<InsurancePolicyDto | null>(null);
  const [overrideStatus, setOverrideStatus] = useState<"Eligible" | "Ineligible" | "Expired">("Eligible");
  const [copayPercent, setCopayPercent] = useState("20");
  const [copayAmount, setCopayAmount] = useState("100");
  const [deductible, setDeductible] = useState("500");
  const [busy, setBusy] = useState(false);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadQueue = useCallback(async () => {
    if (isHydrating || !accessToken) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const q = statusFilter ? `&eligibility_status=${encodeURIComponent(statusFilter)}` : "";
      const res = await apiRequest<InsurancePolicyListResponseDto>(
        `/insurance-policies/queue?page=1&per_page=50${q}`,
        { ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
      );
      setPolicies(res.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale, statusFilter]);

  useEffect(() => {
    void loadQueue();
  }, [loadQueue]);

  const handleRunLiveCheck = async (policy: InsurancePolicyDto) => {
    setBusy(true);
    try {
      const res = await apiRequest<InsurancePolicyDto>(
        `/insurance-policies/${policy.id}/verify-eligibility`,
        {
          method: "POST",
          body: { mode: "NphiesLive" },
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      showToast(
        L(
          locale,
          `${policy.insurer_name} verified: ${res.data.eligibility_status}`,
          `تم التحقق من ${policy.insurer_name}: ${res.data.eligibility_status}`,
        ),
      );
      await loadQueue();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleManualOverride = async () => {
    if (!overrideTarget) return;
    setBusy(true);
    try {
      await apiRequest<InsurancePolicyDto>(
        `/insurance-policies/${overrideTarget.id}/verify-eligibility`,
        {
          method: "POST",
          body: {
            mode: "ManualOverride",
            eligibility_status: overrideStatus,
            copay_percent: copayPercent.trim() ? Number(copayPercent) : null,
            copay_amount: copayAmount.trim() ? Number(copayAmount) : null,
            annual_deductible: deductible.trim() ? Number(deductible) : null,
          },
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      setOverrideTarget(null);
      showToast(L(locale, "Eligibility override saved", "تم حفظ تحديث أهلية التأمين"));
      await loadQueue();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  return (
    <M3AppShell title={L(locale, "Insurance Eligibility", "أهلية التأمين")} activePath="/billing/eligibility">
      <div className="grid min-w-0 max-w-full gap-4">
        <M3Card variant="outlined" title={L(locale, "Policy Verification Queue", "قائمة فحص وثائق التأمين")}>
          <div className="flex flex-wrap items-end justify-between gap-3">
            <p className="text-body-sm text-on-surface-variant">
              {L(
                locale,
                "Run live insurance checks or apply verified copay and deductible terms for clinic patients.",
                "أجرِ فحص أهلية فوري أو حدّث نسب التحمل والاستقطاع لوثائق مرضى العيادة.",
              )}
            </p>
            <div className="min-w-[180px]">
              <M3Select
                label={L(locale, "Filter Eligibility", "تصفية الأهلية")}
                value={statusFilter}
                onChange={(e) => setStatusFilter(e.target.value)}
              >
                <option value="">{L(locale, "All policies", "جميع الوثائق")}</option>
                <option value="Unverified">{L(locale, "Unverified", "غير مفحوصة")}</option>
                <option value="Eligible">{L(locale, "Eligible", "مؤهلة")}</option>
                <option value="Ineligible">{L(locale, "Ineligible", "غير مؤهلة")}</option>
                <option value="Expired">{L(locale, "Expired", "منتهية")}</option>
              </M3Select>
            </div>
          </div>
        </M3Card>

        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading insurance policies…", "جارٍ تحميل وثائق التأمين…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadQueue()} />
        ) : (
          <M3ResponsiveTable
            ariaLabel={L(locale, "Insurance eligibility queue", "قائمة أهلية التأمين")}
            emptyTitle={L(locale, "No insurance policies in queue", "لا توجد وثائق تأمين حالياً")}
            emptyDetail={L(
              locale,
              "Patient insurance policies associated with your clinic will appear here for verification.",
              "ستظهر هنا وثائق التأمين المسجلة لمرضى العيادة للتحقق من أهليتها.",
            )}
            columns={[
              L(locale, "Insurer & Plan", "شركة التأمين والفئة"),
              L(locale, "Policy / Member", "رقم الوثيقة / العضوية"),
              L(locale, "Coverage Dates", "فترة التغطية"),
              L(locale, "Co-Pay", "التحمل"),
              L(locale, "Status", "الحالة"),
              L(locale, "Actions", "إجراءات"),
            ]}
            rows={policies.map((p) => ({
              id: p.id,
              cells: [
                `${p.insurer_name}${p.plan_tier ? ` · ${p.plan_tier}` : ""}`,
                `${p.policy_number_masked ?? "****"} / ${p.member_id_masked ?? "****"}`,
                `${p.coverage_start_date} → ${p.coverage_end_date}`,
                p.copay_percent !== null
                  ? `${p.copay_percent}%${p.copay_amount ? ` (cap ${p.copay_amount} SAR)` : ""}`
                  : p.copay_amount !== null
                    ? `${p.copay_amount} SAR`
                    : "—",
                <M3StatusBadge
                  key={`st-${p.id}`}
                  status={p.eligibility_status === "Eligible" ? "Active" : p.eligibility_status === "Unverified" ? "Pending" : "Failed"}
                  locale={locale}
                />,
                <div key={`act-${p.id}`} className="flex flex-wrap gap-1.5">
                  <M3Button variant="tonal" disabled={busy} onClick={() => void handleRunLiveCheck(p)}>
                    {L(locale, "Verify Live", "فحص فوري")}
                  </M3Button>
                  <M3Button
                    variant="text"
                    onClick={() => {
                      setOverrideTarget(p);
                      setOverrideStatus(p.eligibility_status === "Ineligible" ? "Ineligible" : "Eligible");
                      setCopayPercent(p.copay_percent !== null ? String(p.copay_percent) : "20");
                      setCopayAmount(p.copay_amount !== null ? String(p.copay_amount) : "100");
                      setDeductible(p.annual_deductible !== null ? String(p.annual_deductible) : "500");
                    }}
                  >
                    {L(locale, "Manual Override", "تعديل يدوي")}
                  </M3Button>
                </div>,
              ],
            }))}
          />
        )}
      </div>

      <M3BottomSheet
        open={overrideTarget !== null}
        onClose={() => setOverrideTarget(null)}
        title={L(locale, "Manual Eligibility & Co-Pay Override", "تحديث الأهلية ونسبة التحمل يدوياً")}
      >
        <div className="grid gap-3">
          <M3Select
            label={L(locale, "Eligibility Result", "نتيجة الأهلية")}
            value={overrideStatus}
            onChange={(e) => setOverrideStatus(e.target.value as "Eligible" | "Ineligible" | "Expired")}
          >
            <option value="Eligible">{L(locale, "Eligible", "مؤهل")}</option>
            <option value="Ineligible">{L(locale, "Ineligible", "غير مؤهل")}</option>
            <option value="Expired">{L(locale, "Expired", "منتهي")}</option>
          </M3Select>
          <div className="grid grid-cols-2 gap-2">
            <M3TextField label={L(locale, "Co-Pay (%)", "نسبة التحمل ٪")} type="number" min={0} max={100} value={copayPercent} onChange={(e) => setCopayPercent(e.target.value)} />
            <M3TextField label={L(locale, "Co-Pay Cap (SAR)", "سقف التحمل (ر.س)")} type="number" min={0} value={copayAmount} onChange={(e) => setCopayAmount(e.target.value)} />
          </div>
          <M3TextField label={L(locale, "Annual Deductible (SAR)", "الاستقطاع السنوي (ر.س)")} type="number" min={0} value={deductible} onChange={(e) => setDeductible(e.target.value)} />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setOverrideTarget(null)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button variant="filled" fullWidth disabled={busy} onClick={() => void handleManualOverride()}>
              {L(locale, "Save Verification", "حفظ التحقق")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>
    </M3AppShell>
  );
}

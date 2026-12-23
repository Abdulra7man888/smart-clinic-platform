"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  M3ActionMenu,
  M3Badge,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3Row,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import type { InsurancePolicyDto } from "@/lib/insurance-payouts-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { L } from "./patient-shared";

/**
 * Live Health Insurance Policies card embedded inside SCR-025 (`/patient/billing/methods`).
 * Wired to `GET/POST/PATCH /patients/{patientId}/insurance-policies*`.
 */
export function PatientInsuranceCard({ patientId }: { patientId: string | null }) {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [policies, setPolicies] = useState<InsurancePolicyDto[]>([]);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [sheetOpen, setSheetOpen] = useState(false);
  const [editing, setEditing] = useState<InsurancePolicyDto | null>(null);
  const [insurerName, setInsurerName] = useState("");
  const [planTier, setPlanTier] = useState("");
  const [policyNumber, setPolicyNumber] = useState("");
  const [memberId, setMemberId] = useState("");
  const [startDate, setStartDate] = useState("2026-01-01");
  const [endDate, setEndDate] = useState("2026-12-31");
  const [saving, setSaving] = useState(false);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadPolicies = useCallback(async () => {
    if (isHydrating || !accessToken || !patientId) return;
    setLoadError(null);
    try {
      const res = await apiRequest<{ data: InsurancePolicyDto[] }>(
        `/patients/${patientId}/insurance-policies`,
        { ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
      );
      setPolicies(res.data.data);
    } catch (err) {
      setLoadError(humanizeApiError(err, locale).detail);
    }
  }, [accessToken, isHydrating, locale, patientId]);

  useEffect(() => {
    void loadPolicies();
  }, [loadPolicies]);

  const openAdd = () => {
    setEditing(null);
    setInsurerName("");
    setPlanTier("Gold Network");
    setPolicyNumber("");
    setMemberId("");
    setStartDate("2026-01-01");
    setEndDate("2026-12-31");
    setSheetOpen(true);
  };

  const openEdit = (p: InsurancePolicyDto) => {
    setEditing(p);
    setInsurerName(p.insurer_name);
    setPlanTier(p.plan_tier ?? "");
    setPolicyNumber("");
    setMemberId("");
    setStartDate(p.coverage_start_date);
    setEndDate(p.coverage_end_date);
    setSheetOpen(true);
  };

  const handleSave = async () => {
    if (!patientId || !insurerName.trim() || policyNumber.trim().length < 3 || memberId.trim().length < 3) return;
    setSaving(true);
    try {
      const body = {
        insurer_name: insurerName.trim(),
        plan_tier: planTier.trim() || null,
        policy_number: policyNumber.trim(),
        member_id: memberId.trim(),
        coverage_start_date: startDate,
        coverage_end_date: endDate,
        is_primary: editing ? editing.is_primary : true,
      };
      if (editing) {
        await apiRequest<InsurancePolicyDto>(`/patients/${patientId}/insurance-policies/${editing.id}`, {
          method: "PATCH",
          body,
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        });
        showToast(L(locale, "Insurance policy updated", "تم تحديث وثيقة التأمين"));
      } else {
        await apiRequest<InsurancePolicyDto>(`/patients/${patientId}/insurance-policies`, {
          method: "POST",
          body,
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        });
        showToast(L(locale, "Insurance policy encrypted & saved", "تم تشفير وحفظ وثيقة التأمين"));
      }
      setSheetOpen(false);
      await loadPolicies();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSaving(false);
    }
  };

  return (
    <>
      <M3Card
        variant="outlined"
        className="@min-[760px]:col-span-2"
        title={L(locale, "Health Insurance Coverage", "تغطية التأمين الصحي")}
        aside={
          <M3Button variant="tonal" icon="add" onClick={openAdd}>
            {L(locale, "Add Policy", "إضافة وثيقة")}
          </M3Button>
        }
      >
        <div className="grid gap-2.5">
          {loadError ? (
            <p className="text-body-sm text-error">{loadError}</p>
          ) : policies.length === 0 ? (
            <p className="text-body-sm text-on-surface-variant">
              {L(
                locale,
                "No health insurance policy saved yet. Add your insurance details for faster eligibility verification.",
                "لم يتم حفظ وثيقة تأمين صحي بعد. أضف بيانات تأمينك لتسريع التحقق من الأهلية.",
              )}
            </p>
          ) : (
            policies.map((p) => (
              <M3Row
                key={p.id}
                icon="verified_user"
                title={`${p.insurer_name}${p.plan_tier ? ` · ${p.plan_tier}` : ""}`}
                detail={L(
                  locale,
                  `Policy ${p.policy_number_masked ?? "****"} · Member ${p.member_id_masked ?? "****"} · Valid until ${p.coverage_end_date}`,
                  `الوثيقة ${p.policy_number_masked ?? "****"} · العضوية ${p.member_id_masked ?? "****"} · صالحة حتى ${p.coverage_end_date}`,
                )}
                status={
                  <span className="flex flex-wrap items-center gap-1.5">
                    {p.is_primary && <M3Badge tone="primary">{L(locale, "Primary", "أساسية")}</M3Badge>}
                    <M3StatusBadge
                      status={p.eligibility_status === "Eligible" ? "Active" : p.eligibility_status === "Unverified" ? "Pending" : "Failed"}
                      locale={locale}
                    />
                  </span>
                }
                menu={
                  <M3ActionMenu
                    ariaLabel={L(locale, "Policy actions", "إجراءات الوثيقة")}
                    items={[{ id: "edit", label: L(locale, "Update Policy", "تحديث الوثيقة"), icon: "edit", onClick: () => openEdit(p) }]}
                  />
                }
              />
            ))
          )}
        </div>
      </M3Card>

      <M3BottomSheet
        open={sheetOpen}
        onClose={() => setSheetOpen(false)}
        title={editing ? L(locale, "Update Insurance Policy", "تحديث وثيقة التأمين") : L(locale, "Add Insurance Policy", "إضافة وثيقة تأمين")}
      >
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Insurance Provider", "شركة التأمين")} value={insurerName} onChange={(e) => setInsurerName(e.target.value)} placeholder="Bupa Arabia" />
          <M3TextField label={L(locale, "Plan Tier", "فئة التغطية")} value={planTier} onChange={(e) => setPlanTier(e.target.value)} placeholder="Gold Network" />
          <M3TextField
            label={L(locale, "Policy Number", "رقم الوثيقة")}
            value={policyNumber}
            onChange={(e) => setPolicyNumber(e.target.value)}
            placeholder={editing ? L(locale, "Re-enter full policy number", "أعد إدخال رقم الوثيقة الكامل") : "BP-884102"}
          />
          <M3TextField
            label={L(locale, "Member ID", "رقم العضوية")}
            value={memberId}
            onChange={(e) => setMemberId(e.target.value)}
            placeholder={editing ? L(locale, "Re-enter full member ID", "أعد إدخال رقم العضوية الكامل") : "MEM-991042"}
          />
          <div className="grid grid-cols-2 gap-2">
            <M3TextField label={L(locale, "Coverage Start", "بداية التغطية")} type="date" value={startDate} onChange={(e) => setStartDate(e.target.value)} />
            <M3TextField label={L(locale, "Coverage End", "نهاية التغطية")} type="date" value={endDate} onChange={(e) => setEndDate(e.target.value)} />
          </div>
          {endDate < startDate && (
            <p className="text-body-sm text-error">
              {L(locale, "Coverage end date must be on or after the start date.", "يجب أن يكون تاريخ نهاية التغطية بعد تاريخ البداية أو مساوياً له.")}
            </p>
          )}
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setSheetOpen(false)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button
              variant="filled"
              fullWidth
              disabled={saving || !insurerName.trim() || policyNumber.trim().length < 3 || memberId.trim().length < 3 || endDate < startDate}
              onClick={() => void handleSave()}
            >
              {saving ? L(locale, "Saving…", "جارٍ الحفظ…") : L(locale, "Save Policy", "حفظ الوثيقة")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>
    </>
  );
}

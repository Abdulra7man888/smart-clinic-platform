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
  M3Tabs,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import {
  formatMoney,
  type PromoCodeDto,
  type ServicePricingDto,
  type SubscriptionPlanDto,
} from "@/lib/billing-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-054 — Clinic Service Pricing, Promo Codes & Subscription Plans (`/billing/pricing`).
 * Wired live to `GET/POST/PATCH/DELETE /service-pricings*`, `/promo-codes*`, `/subscription-plans*`.
 */
export function BillingPricingScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [tab, setTab] = useState<"services" | "promos" | "plans">("services");
  const [services, setServices] = useState<ServicePricingDto[]>([]);
  const [promos, setPromos] = useState<PromoCodeDto[]>([]);
  const [plans, setPlans] = useState<SubscriptionPlanDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  // Service sheet state
  const [svcOpen, setSvcOpen] = useState(false);
  const [editSvc, setEditSvc] = useState<ServicePricingDto | null>(null);
  const [svcName, setSvcName] = useState("");
  const [svcCode, setSvcCode] = useState("");
  const [svcFee, setSvcFee] = useState("250");
  const [svcVatRate, setSvcVatRate] = useState("15");
  const [deleteSvc, setDeleteSvc] = useState<ServicePricingDto | null>(null);

  // Promo sheet state
  const [promoOpen, setPromoOpen] = useState(false);
  const [editPromo, setEditPromo] = useState<PromoCodeDto | null>(null);
  const [promoCode, setPromoCode] = useState("");
  const [promoType, setPromoType] = useState<"Percentage" | "FixedAmount">("Percentage");
  const [promoVal, setPromoVal] = useState("15");
  const [promoMax, setPromoMax] = useState("100");
  const [deletePromo, setDeletePromo] = useState<PromoCodeDto | null>(null);

  // Plan sheet state
  const [planOpen, setPlanOpen] = useState(false);
  const [editPlan, setEditPlan] = useState<SubscriptionPlanDto | null>(null);
  const [planCode, setPlanCode] = useState("");
  const [planName, setPlanName] = useState("");
  const [planType, setPlanType] = useState<"MonthlyMembership" | "MultiVisitPackage">("MultiVisitPackage");
  const [planPrice, setPlanPrice] = useState("599");
  const [planVisits, setPlanVisits] = useState("4");

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadAll = useCallback(async () => {
    if (isHydrating || !accessToken) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const ctx = headersRef.current();
      const [sRes, pRes, plRes] = await Promise.all([
        apiRequest<{ data: ServicePricingDto[] }>("/service-pricings", { ctx, onTokenRefreshed: applyAuthRef.current }),
        apiRequest<{ data: PromoCodeDto[] }>("/promo-codes", { ctx, onTokenRefreshed: applyAuthRef.current }),
        apiRequest<{ data: SubscriptionPlanDto[] }>("/subscription-plans", { ctx, onTokenRefreshed: applyAuthRef.current }),
      ]);
      setServices(sRes.data.data);
      setPromos(pRes.data.data);
      setPlans(plRes.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale]);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  const handleSaveService = async () => {
    const feeVal = Number(svcFee);
    if (!svcName.trim() || !svcCode.trim() || !Number.isFinite(feeVal) || feeVal < 0) return;
    setSaving(true);
    try {
      const vatNum = Number(svcVatRate) === 0 ? 0 : 15;
      const body = {
        branch_id: editSvc?.branch_id ?? null,
        department_id: editSvc?.department_id ?? null,
        doctor_id: editSvc?.doctor_id ?? null,
        service_code: svcCode.trim(),
        service_name: svcName.trim(),
        service_name_ar: editSvc?.service_name_ar ?? null,
        visit_type: editSvc?.visit_type ?? null,
        unit_price: feeVal,
        vat_category: vatNum === 0 ? "ExemptHealthcareCitizen" : "Standard15",
        default_vat_rate: vatNum,
      };
      if (editSvc) {
        await apiRequest<ServicePricingDto>(`/service-pricings/${editSvc.id}`, {
          method: "PATCH",
          body,
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        });
        showToast(L(locale, "Service price updated", "تم تحديث سعر الخدمة"));
      } else {
        await apiRequest<ServicePricingDto>("/service-pricings", {
          method: "POST",
          body,
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        });
        showToast(L(locale, "New service added to price list", "تمت إضافة الخدمة لجدول الأسعار"));
      }
      setSvcOpen(false);
      await loadAll();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSaving(false);
    }
  };

  const handleDeleteService = async () => {
    if (!deleteSvc) return;
    setSaving(true);
    try {
      await apiRequest<void>(`/service-pricings/${deleteSvc.id}`, {
        method: "DELETE",
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setDeleteSvc(null);
      showToast(L(locale, "Service deleted", "تم حذف الخدمة"));
      await loadAll();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSaving(false);
    }
  };

  const handleSavePromo = async () => {
    const val = Number(promoVal);
    if (!promoCode.trim() || !Number.isFinite(val) || val <= 0) return;
    setSaving(true);
    try {
      const body = {
        code: promoCode.trim().toUpperCase(),
        description: editPromo?.description ?? null,
        discount_type: promoType,
        discount_value: val,
        max_uses: promoMax.trim() ? Number(promoMax) : null,
        valid_until: editPromo?.valid_until ?? null,
        is_active: editPromo?.is_active ?? true,
      };
      if (editPromo) {
        await apiRequest<PromoCodeDto>(`/promo-codes/${editPromo.id}`, {
          method: "PATCH",
          body,
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        });
        showToast(L(locale, "Promo code updated", "تم تحديث رمز الخصم"));
      } else {
        await apiRequest<PromoCodeDto>("/promo-codes", {
          method: "POST",
          body,
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        });
        showToast(L(locale, "Promo code created", "تم إنشاء رمز الخصم"));
      }
      setPromoOpen(false);
      await loadAll();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSaving(false);
    }
  };

  const handleDeletePromo = async () => {
    if (!deletePromo) return;
    setSaving(true);
    try {
      await apiRequest<void>(`/promo-codes/${deletePromo.id}`, {
        method: "DELETE",
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setDeletePromo(null);
      showToast(L(locale, "Promo code deleted", "تم حذف رمز الخصم"));
      await loadAll();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSaving(false);
    }
  };

  const handleSavePlan = async () => {
    const priceNum = Number(planPrice);
    if (!planCode.trim() || !planName.trim() || !Number.isFinite(priceNum) || priceNum < 0) return;
    setSaving(true);
    try {
      const body = {
        code: planCode.trim(),
        name: planName.trim(),
        name_ar: editPlan?.name_ar ?? null,
        description: editPlan?.description ?? null,
        plan_type: planType,
        price: priceNum,
        billing_interval_days: editPlan?.billing_interval_days ?? (planType === "MonthlyMembership" ? 30 : 90),
        included_visits_count: planVisits.trim() ? Number(planVisits) : null,
        included_visit_types: editPlan?.included_visit_types?.length ? editPlan.included_visit_types : ["Video", "AudioOnly"],
        vat_rate: editPlan?.vat_rate ?? 15,
      };
      if (editPlan) {
        await apiRequest<SubscriptionPlanDto>(`/subscription-plans/${editPlan.id}`, {
          method: "PATCH",
          body,
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        });
        showToast(L(locale, "Care package updated", "تم تحديث الباقة"));
      } else {
        await apiRequest<SubscriptionPlanDto>("/subscription-plans", {
          method: "POST",
          body,
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        });
        showToast(L(locale, "Care package created", "تم إنشاء الباقة"));
      }
      setPlanOpen(false);
      await loadAll();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSaving(false);
    }
  };

  return (
    <M3AppShell title={L(locale, "Service Pricing & Plans", "الأسعار والباقات")} activePath="/billing/pricing">
      <div className="grid min-w-0 max-w-full gap-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <M3Tabs
            ariaLabel={L(locale, "Pricing sections", "أقسام التسعير")}
            value={tab}
            onChange={(k) => setTab(k as "services" | "promos" | "plans")}
            tabs={[
              { value: "services", label: L(locale, `Service Fees (${services.length})`, `رسوم الخدمات (${services.length})`) },
              { value: "promos", label: L(locale, `Promo Codes (${promos.length})`, `رموز الخصم (${promos.length})`) },
              { value: "plans", label: L(locale, `Care Packages (${plans.length})`, `الباقات (${plans.length})`) },
            ]}
          />
          {tab === "services" && (
            <M3Button variant="filled" icon="add" onClick={() => { setEditSvc(null); setSvcName(""); setSvcCode(""); setSvcFee("250"); setSvcVatRate("15"); setSvcOpen(true); }}>
              {L(locale, "Add Service", "إضافة خدمة")}
            </M3Button>
          )}
          {tab === "promos" && (
            <M3Button variant="filled" icon="add" onClick={() => { setEditPromo(null); setPromoCode(""); setPromoType("Percentage"); setPromoVal("15"); setPromoMax("100"); setPromoOpen(true); }}>
              {L(locale, "Add Promo Code", "إضافة رمز خصم")}
            </M3Button>
          )}
          {tab === "plans" && (
            <M3Button variant="filled" icon="add" onClick={() => { setEditPlan(null); setPlanCode(""); setPlanName(""); setPlanType("MultiVisitPackage"); setPlanPrice("599"); setPlanVisits("4"); setPlanOpen(true); }}>
              {L(locale, "Add Package", "إضافة باقة")}
            </M3Button>
          )}
        </div>

        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading pricing catalog…", "جارٍ تحميل جدول الأسعار…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadAll()} />
        ) : tab === "services" ? (
          <M3ResponsiveTable
            ariaLabel={L(locale, "Service pricing catalog", "جدول الأسعار")}
            columns={[L(locale, "Service", "الخدمة"), L(locale, "Code", "الرمز"), L(locale, "Fee", "الرسوم"), L(locale, "VAT", "الضريبة"), L(locale, "Actions", "إجراءات")]}
            rows={services.map((s) => ({
              id: s.id,
              cells: [
                s.service_name,
                s.service_code,
                formatMoney(s.unit_price, s.currency),
                `${s.default_vat_rate}%`,
                <M3ActionMenu
                  key={`act-${s.id}`}
                  ariaLabel={L(locale, `Actions for ${s.service_name}`, `إجراءات ${s.service_name}`)}
                  items={[
                    { id: "edit", label: L(locale, "Edit Service", "تعديل الخدمة"), icon: "edit", onClick: () => { setEditSvc(s); setSvcName(s.service_name); setSvcCode(s.service_code); setSvcFee(String(s.unit_price)); setSvcVatRate(String(s.default_vat_rate)); setSvcOpen(true); } },
                    { id: "delete", label: L(locale, "Delete Service", "حذف الخدمة"), icon: "delete", danger: true, onClick: () => setDeleteSvc(s) },
                  ]}
                />,
              ],
            }))}
          />
        ) : tab === "promos" ? (
          <M3ResponsiveTable
            ariaLabel={L(locale, "Promo codes", "رموز الخصم")}
            columns={[L(locale, "Code", "الرمز"), L(locale, "Discount", "الخصم"), L(locale, "Redemptions", "الاستخدام"), L(locale, "Status", "الحالة"), L(locale, "Actions", "إجراءات")]}
            rows={promos.map((p) => ({
              id: p.id,
              cells: [
                p.code,
                p.discount_type === "Percentage" ? `${p.discount_value}%` : formatMoney(p.discount_value),
                `${p.current_uses} / ${p.max_uses ?? "∞"}`,
                <M3StatusBadge key={`st-${p.id}`} status={p.is_active ? "Active" : "Voided"} locale={locale} />,
                <M3ActionMenu
                  key={`act-${p.id}`}
                  ariaLabel={L(locale, `Actions for ${p.code}`, `إجراءات ${p.code}`)}
                  items={[
                    { id: "edit", label: L(locale, "Edit Promo", "تعديل الرمز"), icon: "edit", onClick: () => { setEditPromo(p); setPromoCode(p.code); setPromoType(p.discount_type); setPromoVal(String(p.discount_value)); setPromoMax(p.max_uses ? String(p.max_uses) : ""); setPromoOpen(true); } },
                    { id: "delete", label: L(locale, "Delete Promo", "حذف الرمز"), icon: "delete", danger: true, onClick: () => setDeletePromo(p) },
                  ]}
                />,
              ],
            }))}
          />
        ) : (
          <M3ResponsiveTable
            ariaLabel={L(locale, "Subscription plans", "باقات الرعاية")}
            columns={[L(locale, "Package", "الباقة"), L(locale, "Code", "الرمز"), L(locale, "Price", "السعر"), L(locale, "Included Visits", "الزيارات المشمولة"), L(locale, "Actions", "إجراءات")]}
            rows={plans.map((pl) => ({
              id: pl.id,
              cells: [
                pl.name,
                pl.code,
                formatMoney(pl.price, pl.currency),
                pl.included_visits_count ?? L(locale, "Unlimited", "غير محدود"),
                <M3ActionMenu
                  key={`act-${pl.id}`}
                  ariaLabel={L(locale, `Actions for ${pl.name}`, `إجراءات ${pl.name}`)}
                  items={[
                    { id: "edit", label: L(locale, "Edit Package", "تعديل الباقة"), icon: "edit", onClick: () => { setEditPlan(pl); setPlanCode(pl.code); setPlanName(pl.name); setPlanType(pl.plan_type); setPlanPrice(String(pl.price)); setPlanVisits(pl.included_visits_count ? String(pl.included_visits_count) : ""); setPlanOpen(true); } },
                  ]}
                />,
              ],
            }))}
          />
        )}
      </div>

      <M3BottomSheet open={svcOpen} onClose={() => setSvcOpen(false)} title={editSvc ? L(locale, "Edit Service Price", "تعديل سعر الخدمة") : L(locale, "Add Billable Service", "إضافة خدمة جديدة")}>
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Service Name", "اسم الخدمة")} value={svcName} onChange={(e) => setSvcName(e.target.value)} />
          <M3TextField label={L(locale, "Billing Code", "رمز الخدمة")} value={svcCode} onChange={(e) => setSvcCode(e.target.value)} placeholder="CPT-99215" />
          <M3TextField label={L(locale, "Base Fee (SAR)", "الرسوم الأساسية (ر.س)")} type="number" min={0} value={svcFee} onChange={(e) => setSvcFee(e.target.value)} />
          <M3Select label={L(locale, "Default VAT Rate", "نسبة الضريبة")} value={svcVatRate} onChange={(e) => setSvcVatRate(e.target.value)}>
            <option value="15">15% Standard VAT</option>
            <option value="0">0% Citizen Healthcare Exempt</option>
          </M3Select>
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setSvcOpen(false)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button variant="filled" fullWidth disabled={saving || !svcName.trim() || !svcCode.trim()} onClick={() => void handleSaveService()}>{L(locale, "Save Service", "حفظ الخدمة")}</M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3BottomSheet open={promoOpen} onClose={() => setPromoOpen(false)} title={editPromo ? L(locale, "Edit Promo Code", "تعديل رمز الخصم") : L(locale, "Create Promo Code", "إنشاء رمز خصم")}>
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Promo Code", "رمز الخصم")} value={promoCode} onChange={(e) => setPromoCode(e.target.value)} placeholder="WELCOME15" />
          <M3Select label={L(locale, "Discount Type", "نوع الخصم")} value={promoType} onChange={(e) => setPromoType(e.target.value as "Percentage" | "FixedAmount")}>
            <option value="Percentage">{L(locale, "Percentage (%)", "نسبة مئوية (٪)")}</option>
            <option value="FixedAmount">{L(locale, "Fixed Amount (SAR)", "مبلغ ثابت (ر.س)")}</option>
          </M3Select>
          <M3TextField label={L(locale, "Discount Value", "قيمة الخصم")} type="number" min={1} value={promoVal} onChange={(e) => setPromoVal(e.target.value)} />
          <M3TextField label={L(locale, "Max Uses (Optional)", "الحد الأقصى للاستخدام")} type="number" min={1} value={promoMax} onChange={(e) => setPromoMax(e.target.value)} />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setPromoOpen(false)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button variant="filled" fullWidth disabled={saving || !promoCode.trim() || Number(promoVal) <= 0} onClick={() => void handleSavePromo()}>{L(locale, "Save Promo", "حفظ الرمز")}</M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3BottomSheet open={planOpen} onClose={() => setPlanOpen(false)} title={editPlan ? L(locale, "Edit Care Package", "تعديل الباقة") : L(locale, "Create Care Package", "إنشاء باقة جديدة")}>
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Package Code", "رمز الباقة")} value={planCode} onChange={(e) => setPlanCode(e.target.value)} placeholder="CARE-4V" />
          <M3TextField label={L(locale, "Package Name", "اسم الباقة")} value={planName} onChange={(e) => setPlanName(e.target.value)} />
          <M3Select label={L(locale, "Plan Type", "نوع الباقة")} value={planType} onChange={(e) => setPlanType(e.target.value as "MonthlyMembership" | "MultiVisitPackage")}>
            <option value="MultiVisitPackage">{L(locale, "Multi-Visit Package", "باقة متعددة الزيارات")}</option>
            <option value="MonthlyMembership">{L(locale, "Monthly Membership", "عضوية شهرية")}</option>
          </M3Select>
          <M3TextField label={L(locale, "Price (SAR)", "السعر (ر.س)")} type="number" min={0} value={planPrice} onChange={(e) => setPlanPrice(e.target.value)} />
          <M3TextField label={L(locale, "Included Visits", "عدد الزيارات المشمولة")} type="number" min={1} value={planVisits} onChange={(e) => setPlanVisits(e.target.value)} />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setPlanOpen(false)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button variant="filled" fullWidth disabled={saving || !planCode.trim() || !planName.trim()} onClick={() => void handleSavePlan()}>{L(locale, "Save Package", "حفظ الباقة")}</M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3Dialog open={deleteSvc !== null} onClose={() => setDeleteSvc(null)} icon="delete" destructive title={L(locale, "Delete Service?", "حذف الخدمة؟")} confirmLabel={L(locale, "Delete", "حذف")} cancelLabel={L(locale, "Cancel", "إلغاء")} onConfirm={() => void handleDeleteService()}>
        <p>{L(locale, `Remove "${deleteSvc?.service_name ?? ""}" from the active price list?`, `هل تريد إزالة "${deleteSvc?.service_name ?? ""}" من جدول الأسعار؟`)}</p>
      </M3Dialog>

      <M3Dialog open={deletePromo !== null} onClose={() => setDeletePromo(null)} icon="delete" destructive title={L(locale, "Delete Promo Code?", "حذف رمز الخصم؟")} confirmLabel={L(locale, "Delete", "حذف")} cancelLabel={L(locale, "Cancel", "إلغاء")} onConfirm={() => void handleDeletePromo()}>
        <p>{L(locale, `Deactivate promo code "${deletePromo?.code ?? ""}"?`, `هل تريد إيقاف رمز الخصم "${deletePromo?.code ?? ""}"؟`)}</p>
      </M3Dialog>
    </M3AppShell>
  );
}

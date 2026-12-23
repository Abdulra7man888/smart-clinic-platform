"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  M3ActionMenu,
  M3Badge,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3Dialog,
  M3Row,
  M3Select,
  M3StateView,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import {
  formatMoney,
  makeIdempotencyKey,
  type EnrollSubscriptionResponseDto,
  type PatientSubscriptionDto,
  type SavedPaymentMethodDto,
  type SubscriptionPlanDto,
} from "@/lib/billing-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { L, PatientShell } from "./patient-shared";

/**
 * SCR-025 — Saved Payment Methods, Care Packages & Health Insurance (`/patient/billing/methods`).
 * Wired live to `GET/POST/DELETE /saved-payment-methods`, `GET /discovery/subscription-plans`,
 * `GET/POST /patients/{patientId}/subscriptions`, and `POST /patient-subscriptions/{id}/cancel`.
 */
export function PatientPaymentMethodsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, user, activePatientProfileId, headersCtx, applyAuthResponse, isHydrating } =
    useAuth();

  const patientId = activePatientProfileId ?? user?.patient_id ?? null;

  const [cards, setCards] = useState<SavedPaymentMethodDto[]>([]);
  const [plans, setPlans] = useState<SubscriptionPlanDto[]>([]);
  const [subs, setSubs] = useState<PatientSubscriptionDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [addCardOpen, setAddCardOpen] = useState(false);
  const [cardBrand, setCardBrand] = useState("Mada");
  const [cardLast4, setCardLast4] = useState("");
  const [cardExpMonth, setCardExpMonth] = useState("12");
  const [cardExpYear, setCardExpYear] = useState("2029");
  const [cardHolder, setCardHolder] = useState("");
  const [savingCard, setSavingCard] = useState(false);
  const [deleteCard, setDeleteCard] = useState<SavedPaymentMethodDto | null>(null);

  const [enrollPlan, setEnrollPlan] = useState<SubscriptionPlanDto | null>(null);
  const [cancelSub, setCancelSub] = useState<PatientSubscriptionDto | null>(null);
  const [busyAction, setBusyAction] = useState(false);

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
      const [cardsRes, plansRes, subsRes] = await Promise.all([
        apiRequest<{ data: SavedPaymentMethodDto[] }>("/saved-payment-methods", {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }),
        apiRequest<{ data: SubscriptionPlanDto[] }>("/discovery/subscription-plans", {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }),
        patientId
          ? apiRequest<{ data: PatientSubscriptionDto[] }>(
              `/patients/${patientId}/subscriptions`,
              { ctx, onTokenRefreshed: applyAuthRef.current },
            )
          : Promise.resolve({ data: { data: [] as PatientSubscriptionDto[] } }),
      ]);
      setCards(cardsRes.data.data);
      setPlans(plansRes.data.data);
      setSubs(subsRes.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale, patientId]);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  const handleSaveCard = async () => {
    if (cardLast4.length !== 4) return;
    setSavingCard(true);
    try {
      const methodType = cardBrand === "Mada" ? "Mada" : "Card";
      await apiRequest<SavedPaymentMethodDto>("/saved-payment-methods", {
        method: "POST",
        body: {
          gateway_provider: "moyasar",
          gateway_token: `tok_${cardBrand.toLowerCase()}_${cardLast4}_${Date.now()}`,
          method_type: methodType,
          card_brand: cardBrand,
          last4: cardLast4,
          exp_month: Number(cardExpMonth) || 12,
          exp_year: Number(cardExpYear) || 2029,
          cardholder_name: cardHolder.trim() || user?.full_name || null,
          is_default: cards.length === 0,
        },
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setCardLast4("");
      setCardHolder("");
      setAddCardOpen(false);
      showToast(L(locale, "Payment card encrypted and saved", "تم تشفير وحفظ بطاقة الدفع بنجاح"));
      await loadAll();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSavingCard(false);
    }
  };

  const handleDeleteCard = async () => {
    if (!deleteCard) return;
    setBusyAction(true);
    try {
      await apiRequest<void>(`/saved-payment-methods/${deleteCard.id}`, {
        method: "DELETE",
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      const label = `${deleteCard.card_brand ?? deleteCard.method_type} •••• ${deleteCard.last4 ?? ""}`;
      setDeleteCard(null);
      showToast(L(locale, `Removed ${label}`, `تمت إزالة ${label}`));
      await loadAll();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyAction(false);
    }
  };

  const handleEnrollPlan = async () => {
    if (!enrollPlan || !patientId) return;
    setBusyAction(true);
    try {
      const defaultCard = cards.find((c) => c.is_default) ?? cards[0] ?? null;
      const res = await apiRequest<EnrollSubscriptionResponseDto>(
        `/patients/${patientId}/subscriptions`,
        {
          method: "POST",
          body: {
            subscription_plan_id: enrollPlan.id,
            auto_renew: enrollPlan.plan_type === "MonthlyMembership",
            saved_payment_method_id: defaultCard?.id ?? null,
          },
          ctx: {
            ...headersRef.current(),
            idempotencyKey: makeIdempotencyKey(`sub-enroll-${enrollPlan.id}`),
          },
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      setEnrollPlan(null);
      showToast(
        L(
          locale,
          `Enrolled! Invoice ${res.data.invoice.invoice_number} is ready in Billing & Invoices.`,
          `تم الاشتراك بنجاح! الفاتورة ${res.data.invoice.invoice_number} جاهزة في صفحة الفواتير.`,
        ),
      );
      await loadAll();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyAction(false);
    }
  };

  const handleCancelSubscription = async () => {
    if (!cancelSub) return;
    setBusyAction(true);
    try {
      await apiRequest<PatientSubscriptionDto>(`/patient-subscriptions/${cancelSub.id}/cancel`, {
        method: "POST",
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setCancelSub(null);
      showToast(L(locale, "Subscription cancelled", "تم إلغاء الباقة بنجاح"));
      await loadAll();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyAction(false);
    }
  };

  const planById = new Map(plans.map((p) => [p.id, p]));

  return (
    <PatientShell
      activePath="/patient/billing/invoices"
      title={L(locale, "Payment Cards & Care Packages", "بطاقات الدفع والباقات")}
    >
      {loading ? (
        <M3StateView variant="loading" title={L(locale, "Loading payment methods…", "جارٍ تحميل وسائل الدفع…")} />
      ) : error ? (
        <M3StateView variant="error" description={error} onAction={() => void loadAll()} />
      ) : (
        <div className="grid min-w-0 max-w-full gap-4 @min-[760px]:grid-cols-2">
          <M3Card variant="outlined" className="@min-[760px]:col-span-2" title={L(locale, "Health Insurance Coverage", "تغطية التأمين الصحي")}>
            <M3Row
              icon="verified_user"
              title={L(locale, "Insurance Policies", "وثائق التأمين الطبي")}
              detail={L(locale, "Active clinic insurance eligibility verification connects automatically at checkout.", "يتم التحقق من أهلية وثائق التأمين الطبي تلقائياً عند الدفع.")}
              status={<M3Badge tone="primary">{L(locale, "Verified at Checkout", "تحقق تلقائي")}</M3Badge>}
            />
          </M3Card>

          <M3Card
            variant="outlined"
            title={L(locale, "Saved Payment Cards", "بطاقات الدفع المحفوظة")}
            aside={
              <M3Button variant="tonal" icon="add" onClick={() => setAddCardOpen(true)}>
                {L(locale, "Add Card", "إضافة بطاقة")}
              </M3Button>
            }
          >
            <div className="grid gap-2.5">
              {cards.length === 0 ? (
                <p className="text-body-sm text-on-surface-variant">
                  {L(
                    locale,
                    "No saved cards yet. Add a card for one-tap consultation checkout.",
                    "لا توجد بطاقات محفوظة بعد. أضف بطاقة للدفع السريع.",
                  )}
                </p>
              ) : (
                cards.map((card) => (
                  <M3Row
                    key={card.id}
                    icon="payments"
                    title={`${card.card_brand ?? card.method_type} •••• ${card.last4 ?? "****"}`}
                    detail={
                      card.exp_month && card.exp_year
                        ? L(
                            locale,
                            `Expires ${String(card.exp_month).padStart(2, "0")}/${card.exp_year}`,
                            `تنتهي ${String(card.exp_month).padStart(2, "0")}/${card.exp_year}`,
                          )
                        : card.gateway_provider
                    }
                    status={
                      card.is_default ? (
                        <M3Badge tone="primary">{L(locale, "Default", "افتراضية")}</M3Badge>
                      ) : undefined
                    }
                    menu={
                      <M3ActionMenu
                        ariaLabel={L(locale, "Card actions", "إجراءات البطاقة")}
                        items={[
                          {
                            id: "remove",
                            label: L(locale, "Remove Card", "حذف البطاقة"),
                            icon: "delete",
                            danger: true,
                            onClick: () => setDeleteCard(card),
                          },
                        ]}
                      />
                    }
                  />
                ))
              )}
            </div>
          </M3Card>

          <M3Card
            variant="outlined"
            title={L(locale, "My Care Subscriptions", "باقاتي واشتراكاتي")}
          >
            <div className="grid gap-2.5">
              {subs.length === 0 ? (
                <p className="text-body-sm text-on-surface-variant">
                  {L(
                    locale,
                    "No active subscriptions yet. Browse available care packages below.",
                    "لا توجد اشتراكات نشطة بعد. تصفح الباقات المتاحة أدناه.",
                  )}
                </p>
              ) : (
                subs.map((sub) => {
                  const plan = planById.get(sub.subscription_plan_id);
                  return (
                    <M3Row
                      key={sub.id}
                      icon="verified_user"
                      title={
                        plan
                          ? locale === "ar" && plan.name_ar
                            ? plan.name_ar
                            : plan.name
                          : L(locale, "Care Membership", "عضوية رعاية صحية")
                      }
                      detail={
                        sub.remaining_visits !== null
                          ? L(
                              locale,
                              `${sub.remaining_visits} visits remaining · Renews ${sub.auto_renew ? "automatically" : "manually"}`,
                              `المتبقي ${sub.remaining_visits} زيارات · التجديد ${sub.auto_renew ? "تلقائي" : "يدوي"}`,
                            )
                          : L(
                              locale,
                              `Valid until ${new Date(sub.current_period_end).toLocaleDateString()}`,
                              `صالح حتى ${new Date(sub.current_period_end).toLocaleDateString("ar-SA")}`,
                            )
                      }
                      status={<M3StatusBadge status={sub.status} locale={locale} />}
                      menu={
                        sub.status === "Active" ? (
                          <M3ActionMenu
                            ariaLabel={L(locale, "Subscription actions", "إجراءات الاشتراك")}
                            items={[
                              {
                                id: "cancel",
                                label: L(locale, "Cancel Subscription", "إلغاء الاشتراك"),
                                icon: "delete",
                                danger: true,
                                onClick: () => setCancelSub(sub),
                              },
                            ]}
                          />
                        ) : undefined
                      }
                    />
                  );
                })
              )}
            </div>
          </M3Card>

          {plans.length > 0 && (
            <M3Card
              variant="outlined"
              className="@min-[760px]:col-span-2"
              title={L(locale, "Available Care Memberships & Visit Packages", "الباقات والعضويات المتاحة")}
            >
              <div className="grid gap-2.5">
                {plans.map((plan) => (
                  <M3Row
                    key={plan.id}
                    icon="verified_user"
                    title={`${locale === "ar" && plan.name_ar ? plan.name_ar : plan.name} · ${formatMoney(plan.price, plan.currency)}`}
                    detail={
                      plan.description ??
                      L(
                        locale,
                        `${plan.included_visits_count ?? "Unlimited"} included visits (${plan.included_visit_types.join(", ")})`,
                        `${plan.included_visits_count ?? "غير محدود"} زيارة مشمولة`,
                      )
                    }
                    actions={
                      <M3Button variant="tonal" onClick={() => setEnrollPlan(plan)}>
                        {L(locale, "Subscribe", "اشتراك")}
                      </M3Button>
                    }
                  />
                ))}
              </div>
            </M3Card>
          )}
        </div>
      )}

      <M3BottomSheet
        open={addCardOpen}
        onClose={() => setAddCardOpen(false)}
        title={L(locale, "Add Payment Card", "إضافة بطاقة دفع")}
      >
        <div className="grid gap-3">
          <M3Select
            label={L(locale, "Card Network", "نوع البطاقة")}
            value={cardBrand}
            onChange={(e) => setCardBrand(e.target.value)}
          >
            <option value="Mada">Mada</option>
            <option value="Visa">Visa</option>
            <option value="Mastercard">Mastercard</option>
          </M3Select>
          <M3TextField
            label={L(locale, "Cardholder Name", "الاسم على البطاقة")}
            placeholder="Sara Al-Mansour"
            value={cardHolder}
            onChange={(e) => setCardHolder(e.target.value)}
          />
          <M3TextField
            label={L(locale, "Last 4 Digits", "آخر ٤ أرقام")}
            maxLength={4}
            placeholder="4242"
            value={cardLast4}
            onChange={(e) => setCardLast4(e.target.value.replace(/\D/g, "").slice(0, 4))}
          />
          <div className="grid grid-cols-2 gap-2">
            <M3TextField
              label={L(locale, "Expiry Month (1-12)", "شهر الانتهاء")}
              type="number"
              min={1}
              max={12}
              value={cardExpMonth}
              onChange={(e) => setCardExpMonth(e.target.value)}
            />
            <M3TextField
              label={L(locale, "Expiry Year", "سنة الانتهاء")}
              type="number"
              min={2024}
              value={cardExpYear}
              onChange={(e) => setCardExpYear(e.target.value)}
            />
          </div>
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setAddCardOpen(false)}>
              {L(locale, "Cancel", "إلغاء")}
            </M3Button>
            <M3Button
              variant="filled"
              fullWidth
              disabled={savingCard || cardLast4.length !== 4}
              onClick={() => void handleSaveCard()}
            >
              {savingCard ? L(locale, "Saving…", "جارٍ الحفظ…") : L(locale, "Save Card", "حفظ البطاقة")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3Dialog
        open={deleteCard !== null}
        onClose={() => setDeleteCard(null)}
        icon="delete"
        destructive
        title={L(locale, "Remove Payment Card?", "حذف بطاقة الدفع؟")}
        confirmLabel={busyAction ? L(locale, "Removing…", "جارٍ الحذف…") : L(locale, "Remove", "حذف")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => void handleDeleteCard()}
      >
        <p>{L(locale, `Remove ${deleteCard?.card_brand ?? deleteCard?.method_type ?? ""} •••• ${deleteCard?.last4 ?? ""} from your saved payment methods?`, `هل تريد إزالة البطاقة •••• ${deleteCard?.last4 ?? ""} من وسائل الدفع المحفوظة؟`)}</p>
      </M3Dialog>

      <M3Dialog
        open={enrollPlan !== null}
        onClose={() => setEnrollPlan(null)}
        icon="verified_user"
        title={L(locale, "Confirm Package Subscription", "تأكيد الاشتراك في الباقة")}
        confirmLabel={busyAction ? L(locale, "Enrolling…", "جارٍ الاشتراك…") : L(locale, "Subscribe Now", "تأكيد الاشتراك")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => void handleEnrollPlan()}
      >
        <p>{L(locale, `Enroll in "${enrollPlan?.name ?? ""}" for ${formatMoney(enrollPlan?.price ?? 0, enrollPlan?.currency)}? An official tax invoice will be generated immediately.`, `هل تريد الاشتراك في "${enrollPlan?.name_ar ?? enrollPlan?.name ?? ""}" بقيمة ${formatMoney(enrollPlan?.price ?? 0, enrollPlan?.currency)}؟ سيتم إصدار فاتورة ضريبية فوراً.`)}</p>
      </M3Dialog>

      <M3Dialog
        open={cancelSub !== null}
        onClose={() => setCancelSub(null)}
        icon="warning"
        destructive
        title={L(locale, "Cancel Subscription?", "إلغاء الاشتراك؟")}
        confirmLabel={busyAction ? L(locale, "Cancelling…", "جارٍ الإلغاء…") : L(locale, "Cancel Plan", "تأكيد الإلغاء")}
        cancelLabel={L(locale, "Keep Active", "إبقاء الاشتراك")}
        onConfirm={() => void handleCancelSubscription()}
      >
        <p>{L(locale, "Auto-renewal will be stopped immediately and the subscription will be marked cancelled.", "سيتم إيقاف التجديد التلقائي فوراً وتحديث حالة الاشتراك إلى ملغى.")}</p>
      </M3Dialog>
    </PatientShell>
  );
}

"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  M3Badge,
  M3Button,
  M3Card,
  M3Dialog,
  M3Row,
  M3SafetyBanner,
  M3StateView,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import {
  formatMoney,
  invoiceTypeLabel,
  makeIdempotencyKey,
  taxStatusLabel,
  type InvoiceDto,
  type InvoiceListResponseDto,
  type PaymentDto,
  type PaymentListResponseDto,
} from "@/lib/billing-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-050 — Refunds, Failed Payment Retries & Linked Credit Notes (`/billing/refunds`).
 * Wired live to `GET /payments`, `GET /invoices`, `POST /payments/{id}/refund`,
 * and `POST /invoices/{id}/payments/retry`.
 */
export function BillingRefundsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [payments, setPayments] = useState<PaymentDto[]>([]);
  const [creditNotes, setCreditNotes] = useState<InvoiceDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [refundTarget, setRefundTarget] = useState<PaymentDto | null>(null);
  const [refundAmount, setRefundAmount] = useState("");
  const [auditReason, setAuditReason] = useState("Approved per 24-hour cancellation policy");
  const [busy, setBusy] = useState(false);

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
      const [payRes, invRes] = await Promise.all([
        apiRequest<PaymentListResponseDto>("/payments?page=1&per_page=50", {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }),
        apiRequest<InvoiceListResponseDto>("/invoices?page=1&per_page=50", {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }),
      ]);
      setPayments(payRes.data.data);
      setCreditNotes(invRes.data.data.filter((i) => i.invoice_type === "CreditNote" || i.status === "Voided"));
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const handleConfirmRefund = async () => {
    if (!refundTarget || Number(refundAmount) <= 0 || auditReason.trim().length < 5) return;
    setBusy(true);
    try {
      await apiRequest<PaymentDto>(`/payments/${refundTarget.id}/refund`, {
        method: "POST",
        body: {
          amount: Number(refundAmount),
          refund_reason: auditReason.trim(),
        },
        ctx: { ...headersRef.current(), idempotencyKey: makeIdempotencyKey(`refund-${refundTarget.id}`) },
        onTokenRefreshed: applyAuthRef.current,
      });
      setRefundTarget(null);
      showToast(
        L(
          locale,
          "Refund processed and linked tax credit note issued",
          "تم تنفيذ الاسترداد وإصدار الإشعار الدائن تلقائياً",
        ),
      );
      await loadData();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleRetryFailed = async (p: PaymentDto) => {
    setBusy(true);
    try {
      await apiRequest<PaymentDto>(`/invoices/${p.invoice_id}/payments/retry`, {
        method: "POST",
        body: {
          payment_type: "Capture",
          payment_method: p.payment_method,
          amount: p.amount,
        },
        ctx: { ...headersRef.current(), idempotencyKey: makeIdempotencyKey(`retry-${p.id}`) },
        onTokenRefreshed: applyAuthRef.current,
      });
      showToast(L(locale, "Payment retry succeeded", "نجحت إعادة محاولة التحصيل"));
      await loadData();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const refundablePayments = payments.filter((p) => p.payment_type === "Capture");

  return (
    <M3AppShell title={L(locale, "Refunds & Voids", "الاسترداد والإلغاء")} activePath="/billing">
      <div className="grid min-w-0 max-w-full gap-4">
        <M3SafetyBanner
          variant="warning"
          title={L(locale, "Dual-Control Refund Audit", "تدقيق عمليات الاسترداد")}
          description={L(
            locale,
            "All refunds automatically generate an official linked credit note and are permanently logged with a reason.",
            "يُصدر كل استرداد إشعاراً دائناً رسمياً تلقائياً ويُسجل بشكل دائم مع السبب في سجل التدقيق.",
          )}
        />

        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading payments…", "جارٍ تحميل المدفوعات…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadData()} />
        ) : (
          <>
            <M3Card variant="outlined" title={L(locale, "Payment Ledger & Refund Queue", "سجل المدفوعات والاسترداد")}>
              <div className="grid gap-2.5">
                {refundablePayments.length === 0 ? (
                  <p className="text-body-sm text-on-surface-variant">
                    {L(locale, "No captured or failed payments recorded yet.", "لا توجد مدفوعات مسجلة بعد.")}
                  </p>
                ) : (
                  refundablePayments.map((p) => (
                    <M3Row
                      key={p.id}
                      icon="receipt"
                      title={`${p.payment_method} · ${formatMoney(p.amount, p.currency)}`}
                      detail={`${p.gateway_provider ?? "clinic"} · ${p.gateway_transaction_id ?? p.idempotency_key}${
                        p.failure_message ? ` · ${p.failure_message}` : ""
                      }`}
                      status={<M3StatusBadge status={p.status} locale={locale} />}
                      actions={
                        p.status === "Captured" ? (
                          <M3Button
                            variant="filled"
                            icon="currency_exchange"
                            onClick={() => {
                              setRefundTarget(p);
                              setRefundAmount(p.amount.toFixed(2));
                            }}
                          >
                            {L(locale, "Issue Refund", "تنفيذ الاسترداد")}
                          </M3Button>
                        ) : p.status === "Failed" ? (
                          <M3Button variant="tonal" disabled={busy} onClick={() => void handleRetryFailed(p)}>
                            {L(locale, "Retry Capture", "إعادة المحاولة")}
                          </M3Button>
                        ) : undefined
                      }
                    />
                  ))
                )}
              </div>
            </M3Card>

            {creditNotes.length > 0 && (
              <M3Card variant="outlined" title={L(locale, "Credit Notes & Voided Invoices", "الإشعارات الدائنة والفواتير الملغاة")}>
                <div className="grid gap-2.5">
                  {creditNotes.map((cn) => (
                    <M3Row
                      key={cn.id}
                      icon="receipt"
                      title={`${cn.invoice_number} · ${formatMoney(cn.total_amount, cn.currency)}`}
                      detail={cn.void_reason ?? cn.items[0]?.description ?? invoiceTypeLabel(cn.invoice_type, locale)}
                      status={
                        <span className="flex flex-wrap items-center gap-1.5">
                          <M3StatusBadge status={cn.status} locale={locale} />
                          <M3Badge tone="primary">{taxStatusLabel(cn.zatca_clearance_status, locale)}</M3Badge>
                        </span>
                      }
                    />
                  ))}
                </div>
              </M3Card>
            )}
          </>
        )}
      </div>

      <M3Dialog
        open={refundTarget !== null}
        onClose={() => setRefundTarget(null)}
        icon="currency_exchange"
        destructive
        title={L(locale, "Confirm Refund Issuance?", "تأكيد تنفيذ الاسترداد؟")}
        confirmLabel={busy ? L(locale, "Refunding…", "جارٍ الاسترداد…") : L(locale, `Refund ${refundAmount} SAR`, `استرداد ${refundAmount} ر.س`)}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => void handleConfirmRefund()}
      >
        <div className="grid gap-3">
          <p>
            {L(
              locale,
              "Issue a full or partial gateway refund and automatically trigger a linked tax credit note?",
              "هل تريد تنفيذ استرداد كامل أو جزئي وإصدار إشعار دائن مرتبط تلقائياً؟",
            )}
          </p>
          <M3TextField
            label={L(locale, "Refund Amount (SAR)", "مبلغ الاسترداد (ر.س)")}
            type="number"
            min={0.01}
            value={refundAmount}
            onChange={(e) => setRefundAmount(e.target.value)}
          />
          <M3TextField
            label={L(locale, "Audit Reason (min 5 chars)", "سبب الاسترداد")}
            value={auditReason}
            onChange={(e) => setAuditReason(e.target.value)}
          />
        </div>
      </M3Dialog>
    </M3AppShell>
  );
}

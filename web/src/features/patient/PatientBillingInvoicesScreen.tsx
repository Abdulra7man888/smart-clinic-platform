"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import Link from "next/link";
import {
  M3Badge,
  M3Button,
  M3Dialog,
  M3ResponsiveTable,
  M3StateView,
  M3StatsGrid,
  M3StatusBadge,
} from "@/components/m3";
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
  type PresignedDownloadDto,
  type SavedPaymentMethodDto,
} from "@/lib/billing-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { L, PatientShell } from "./patient-shared";

/**
 * SCR-024 — Patient Billing & Invoices (`/patient/billing/invoices`).
 * Wired live to `GET /invoices`, `GET /saved-payment-methods`,
 * `POST /invoices/{id}/payments`, and `GET /invoices/{id}/pdf-url`.
 */
export function PatientBillingInvoicesScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [invoices, setInvoices] = useState<InvoiceDto[]>([]);
  const [methods, setMethods] = useState<SavedPaymentMethodDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [paying, setPaying] = useState<InvoiceDto | null>(null);
  const [submitting, setSubmitting] = useState(false);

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
      const [invRes, pmRes] = await Promise.all([
        apiRequest<InvoiceListResponseDto>("/invoices?limit=30", {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }),
        apiRequest<{ data: SavedPaymentMethodDto[] }>("/saved-payment-methods", {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }).catch(() => ({ data: { data: [] as SavedPaymentMethodDto[] } })),
      ]);
      setInvoices(invRes.data.data);
      setMethods(pmRes.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const defaultMethod = methods.find((m) => m.is_default) ?? methods[0] ?? null;
  const dueInvoices = invoices.filter(
    (i) =>
      (i.status === "Issued" || i.status === "PartiallyPaid") &&
      i.invoice_type !== "CreditNote" &&
      i.patient_responsibility_amount > i.amount_paid,
  );
  const dueTotal = dueInvoices.reduce(
    (acc, i) => acc + Math.max(0, i.patient_responsibility_amount - i.amount_paid),
    0,
  );

  const handlePayNow = async () => {
    if (!paying) return;
    setSubmitting(true);
    try {
      const balance = Math.max(0.01, paying.patient_responsibility_amount - paying.amount_paid);
      const ctx = {
        ...headersRef.current(),
        idempotencyKey: makeIdempotencyKey(`pat-pay-${paying.id}`),
      };
      await apiRequest<PaymentDto>(`/invoices/${paying.id}/payments`, {
        method: "POST",
        body: {
          payment_type: "Capture",
          payment_method: defaultMethod?.method_type ?? "Mada",
          saved_payment_method_id: defaultMethod?.id ?? null,
          amount: Number(balance.toFixed(2)),
        },
        ctx,
        onTokenRefreshed: applyAuthRef.current,
      });
      const paidNo = paying.invoice_number;
      setPaying(null);
      showToast(L(locale, `Invoice ${paidNo} paid successfully`, `تم سداد الفاتورة ${paidNo} بنجاح`));
      await loadData();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSubmitting(false);
    }
  };

  const handleDownloadReceipt = async (inv: InvoiceDto) => {
    try {
      const res = await apiRequest<PresignedDownloadDto>(`/invoices/${inv.id}/pdf-url`, {
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      if (typeof window !== "undefined") {
        window.open(res.data.download_url, "_blank", "noopener,noreferrer");
      }
      showToast(
        L(
          locale,
          `Opened tax receipt for ${inv.invoice_number}`,
          `تم فتح الإيصال الضريبي للفاتورة ${inv.invoice_number}`,
        ),
      );
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    }
  };

  const invoiceServiceLabel = (inv: InvoiceDto) => {
    const first = inv.items[0];
    if (!first) return inv.invoice_type;
    return locale === "ar" && first.description_ar ? first.description_ar : first.description;
  };

  return (
    <PatientShell
      activePath="/patient/billing/invoices"
      title={L(locale, "Billing & Invoices", "الفواتير والمدفوعات")}
    >
      <div className="grid min-w-0 max-w-full gap-4">
        <M3StatsGrid
          items={[
            {
              label: L(locale, "Balance Due", "المبلغ المستحق"),
              value: formatMoney(dueTotal),
              detail:
                dueTotal === 0
                  ? L(locale, "All invoices paid", "جميع الفواتير مسددة")
                  : L(locale, "Ready for instant checkout", "جاهزة للدفع الفوري"),
              tone: dueTotal === 0 ? "success" : "warning",
            },
            {
              label: L(locale, "Total Invoices", "إجمالي الفواتير"),
              value: invoices.length,
              detail: L(locale, "Official tax receipts", "إيصالات ضريبية معتمدة"),
              tone: "primary",
            },
            {
              label: L(locale, "Saved Payment Methods", "وسائل الدفع المحفوظة"),
              value: methods.length,
              detail: defaultMethod
                ? `${defaultMethod.card_brand ?? defaultMethod.method_type}${
                    defaultMethod.last4 ? ` •••• ${defaultMethod.last4}` : ""
                  }`
                : L(locale, "Add a card for fast checkout", "أضف بطاقة للدفع السريع"),
            },
          ]}
        />

        <div className="flex flex-wrap justify-start gap-2">
          <Link href="/patient/billing/methods">
            <M3Button variant="tonal" icon="verified_user">
              {L(locale, "Manage Cards & Packages", "إدارة البطاقات والباقات")}
            </M3Button>
          </Link>
        </div>

        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading invoices…", "جارٍ تحميل الفواتير…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadData()} />
        ) : (
          <M3ResponsiveTable
            ariaLabel={L(locale, "Patient invoices", "فواتير المريض")}
            emptyTitle={L(locale, "No invoices yet", "لا توجد فواتير بعد")}
            emptyDetail={L(
              locale,
              "Your consultation receipts and package invoices will appear here.",
              "ستظهر فواتير الاستشارات والباقات الخاصة بك هنا.",
            )}
            columns={[
              L(locale, "Invoice #", "رقم الفاتورة"),
              L(locale, "Service", "الخدمة"),
              L(locale, "Total (incl. VAT)", "الإجمالي شامل الضريبة"),
              L(locale, "Status", "الحالة"),
              L(locale, "Action", "إجراء"),
            ]}
            rows={invoices.map((inv) => {
              const payable =
                (inv.status === "Issued" || inv.status === "PartiallyPaid") &&
                inv.invoice_type !== "CreditNote" &&
                inv.patient_responsibility_amount > inv.amount_paid;
              return {
                id: inv.id,
                cells: [
                  <span key={`no-${inv.id}`} className="flex flex-wrap items-center gap-1.5">
                    <span>{inv.invoice_number}</span>
                    {inv.invoice_type !== "SimplifiedTaxInvoice" && (
                      <M3Badge tone="neutral">{invoiceTypeLabel(inv.invoice_type, locale)}</M3Badge>
                    )}
                  </span>,
                  invoiceServiceLabel(inv),
                  `${formatMoney(inv.total_amount, inv.currency)}${
                    inv.vat_amount > 0
                      ? ` (${L(locale, "VAT", "الضريبة")} ${inv.vat_amount.toFixed(2)})`
                      : ` (${L(locale, "0% VAT", "معفى ضريبياً")})`
                  }`,
                  <span key={`st-${inv.id}`} className="flex flex-wrap items-center gap-1.5">
                    <M3StatusBadge
                      status={inv.status === "Issued" ? "Due" : inv.status}
                      locale={locale}
                    />
                    {inv.zatca_clearance_status !== "Pending" && (
                      <M3Badge tone="primary">{taxStatusLabel(inv.zatca_clearance_status, locale)}</M3Badge>
                    )}
                  </span>,
                  payable ? (
                    <M3Button key={`pay-${inv.id}`} variant="filled" onClick={() => setPaying(inv)}>
                      {L(locale, "Pay Now", "ادفع الآن")}
                    </M3Button>
                  ) : (
                    <M3Button
                      key={`dl-${inv.id}`}
                      variant="text"
                      icon="download"
                      onClick={() => void handleDownloadReceipt(inv)}
                    >
                      {L(locale, "Receipt", "الإيصال")}
                    </M3Button>
                  ),
                ],
              };
            })}
          />
        )}

        <M3Dialog
          open={paying !== null}
          onClose={() => setPaying(null)}
          icon="payments"
          title={L(locale, "Confirm Payment", "تأكيد الدفع")}
          confirmLabel={
            submitting
              ? L(locale, "Processing…", "جارٍ الدفع…")
              : L(
                  locale,
                  `Pay ${formatMoney(
                    paying ? Math.max(0, paying.patient_responsibility_amount - paying.amount_paid) : 0,
                    paying?.currency,
                  )}`,
                  `دفع ${formatMoney(
                    paying ? Math.max(0, paying.patient_responsibility_amount - paying.amount_paid) : 0,
                    paying?.currency,
                  )}`,
                )
          }
          cancelLabel={L(locale, "Cancel", "إلغاء")}
          onConfirm={() => void handlePayNow()}
        >
          <p>
            {L(
              locale,
              `Pay invoice ${paying?.invoice_number ?? ""} using ${
                defaultMethod
                  ? `${defaultMethod.card_brand ?? defaultMethod.method_type} •••• ${defaultMethod.last4 ?? ""}`
                  : "Mada instant checkout"
              }?`,
              `هل تريد سداد الفاتورة ${paying?.invoice_number ?? ""} عبر ${
                defaultMethod
                  ? `${defaultMethod.card_brand ?? defaultMethod.method_type} •••• ${defaultMethod.last4 ?? ""}`
                  : "الدفع الفوري مدى"
              }؟`,
            )}
          </p>
        </M3Dialog>
      </div>
    </PatientShell>
  );
}

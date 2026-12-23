"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import Link from "next/link";
import {
  M3ActionMenu,
  M3Badge,
  M3BottomSheet,
  M3Button,
  M3Dialog,
  M3ResponsiveTable,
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
  invoiceTypeLabel,
  makeIdempotencyKey,
  taxStatusLabel,
  type InvoiceDto,
  type InvoiceListResponseDto,
  type PaymentDto,
  type PaymentListResponseDto,
  type PresignedDownloadDto,
  type SendPaymentLinkResponseDto,
} from "@/lib/billing-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-049 — Billing Specialist Invoices & Payments Desk (`/billing`).
 * Wired live to `GET /invoices`, `GET /payments`, `POST /invoices/{id}/payments/retry`,
 * `POST /invoices/{id}/send-payment-link`, `POST /invoices/{id}/fee-items`,
 * `POST /invoices/{id}/credit-notes`, `GET /invoices/{id}/pdf-url`, and `POST /invoices/{id}/void`.
 */
export function BillingInvoicesScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [invoices, setInvoices] = useState<InvoiceDto[]>([]);
  const [payments, setPayments] = useState<PaymentDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [statusFilter, setStatusFilter] = useState<string>("");

  const [voidTarget, setVoidTarget] = useState<InvoiceDto | null>(null);
  const [voidReason, setVoidReason] = useState("Duplicate invoice cancelled prior to payment");

  const [noteTarget, setNoteTarget] = useState<InvoiceDto | null>(null);
  const [noteType, setNoteType] = useState<"CreditNote" | "DebitNote">("CreditNote");
  const [noteAmount, setNoteAmount] = useState("50");
  const [noteReason, setNoteReason] = useState("Billing adjustment per clinic policy");

  const [feeTarget, setFeeTarget] = useState<InvoiceDto | null>(null);
  const [feeType, setFeeType] = useState<"LateCancelFee" | "NoShowFee">("LateCancelFee");
  const [feeAmount, setFeeAmount] = useState("75");
  const [feeDesc, setFeeDesc] = useState("Late cancellation fee");

  const [linkTarget, setLinkTarget] = useState<InvoiceDto | null>(null);
  const [linkChannel, setLinkChannel] = useState<"Email" | "SMS" | "WhatsApp">("Email");
  const [busy, setBusy] = useState(false);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadLedger = useCallback(async () => {
    if (isHydrating || !accessToken) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const ctx = headersRef.current();
      const q = statusFilter ? `&status=${encodeURIComponent(statusFilter)}` : "";
      const [invRes, payRes] = await Promise.all([
        apiRequest<InvoiceListResponseDto>(`/invoices?page=1&per_page=50${q}`, {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }),
        apiRequest<PaymentListResponseDto>("/payments?page=1&per_page=50", {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }).catch(() => ({ data: { data: [] as PaymentDto[], meta: { has_more: false } } })),
      ]);
      setInvoices(invRes.data.data);
      setPayments(payRes.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale, statusFilter]);

  useEffect(() => {
    void loadLedger();
  }, [loadLedger]);

  const collectedTotal = payments
    .filter((p) => p.payment_type === "Capture" && p.status === "Captured")
    .reduce((sum, p) => sum + p.amount, 0);
  const openBalance = invoices
    .filter((i) => (i.status === "Issued" || i.status === "PartiallyPaid") && i.invoice_type !== "CreditNote")
    .reduce((sum, i) => sum + Math.max(0, i.patient_responsibility_amount - i.amount_paid), 0);
  const vatTotal = invoices
    .filter((i) => i.status !== "Voided" && i.invoice_type !== "CreditNote")
    .reduce((sum, i) => sum + i.vat_amount, 0);
  const clearedCount = invoices.filter(
    (i) => i.zatca_clearance_status === "Cleared" || i.zatca_clearance_status === "Reported",
  ).length;

  const handleCaptureRetry = async (inv: InvoiceDto) => {
    setBusy(true);
    try {
      const remaining = Math.max(0.01, inv.patient_responsibility_amount - inv.amount_paid);
      await apiRequest<PaymentDto>(`/invoices/${inv.id}/payments/retry`, {
        method: "POST",
        body: {
          payment_type: "Capture",
          payment_method: "Card",
          amount: Number(remaining.toFixed(2)),
        },
        ctx: { ...headersRef.current(), idempotencyKey: makeIdempotencyKey(`bill-retry-${inv.id}`) },
        onTokenRefreshed: applyAuthRef.current,
      });
      showToast(L(locale, `Recorded payment for ${inv.invoice_number}`, `تم تسجيل الدفع للفاتورة ${inv.invoice_number}`));
      await loadLedger();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleDownloadPdf = async (inv: InvoiceDto) => {
    try {
      const res = await apiRequest<PresignedDownloadDto>(`/invoices/${inv.id}/pdf-url`, {
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      if (typeof window !== "undefined") {
        window.open(res.data.download_url, "_blank", "noopener,noreferrer");
      }
      showToast(L(locale, `Opened tax PDF for ${inv.invoice_number}`, `تم فتح ملف الفاتورة ${inv.invoice_number}`));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    }
  };

  const handleConfirmVoid = async () => {
    if (!voidTarget || voidReason.trim().length < 5) return;
    setBusy(true);
    try {
      await apiRequest<InvoiceDto>(`/invoices/${voidTarget.id}/void`, {
        method: "POST",
        body: { void_reason: voidReason.trim() },
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      const num = voidTarget.invoice_number;
      setVoidTarget(null);
      showToast(L(locale, `Invoice ${num} voided`, `تم إلغاء الفاتورة ${num}`));
      await loadLedger();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleIssueNote = async () => {
    if (!noteTarget || Number(noteAmount) <= 0 || noteReason.trim().length < 5) return;
    setBusy(true);
    try {
      const res = await apiRequest<InvoiceDto>(`/invoices/${noteTarget.id}/credit-notes`, {
        method: "POST",
        body: {
          note_type: noteType,
          reason: noteReason.trim(),
          adjustment_amount: Number(noteAmount),
        },
        ctx: { ...headersRef.current(), idempotencyKey: makeIdempotencyKey(`note-${noteTarget.id}`) },
        onTokenRefreshed: applyAuthRef.current,
      });
      setNoteTarget(null);
      showToast(
        L(
          locale,
          `Issued ${res.data.invoice_type} ${res.data.invoice_number}`,
          `تم إصدار الإشعار ${res.data.invoice_number}`,
        ),
      );
      await loadLedger();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleAddFee = async () => {
    if (!feeTarget || Number(feeAmount) <= 0 || !feeDesc.trim()) return;
    setBusy(true);
    try {
      const res = await apiRequest<InvoiceDto>(`/invoices/${feeTarget.id}/fee-items`, {
        method: "POST",
        body: {
          item_type: feeType,
          unit_price: Number(feeAmount),
          description: feeDesc.trim(),
        },
        ctx: { ...headersRef.current(), idempotencyKey: makeIdempotencyKey(`fee-${feeTarget.id}`) },
        onTokenRefreshed: applyAuthRef.current,
      });
      setFeeTarget(null);
      showToast(L(locale, `Applied fee via ${res.data.invoice_number}`, `تم تطبيق الرسوم (${res.data.invoice_number})`));
      await loadLedger();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleSendPaymentLink = async () => {
    if (!linkTarget) return;
    setBusy(true);
    try {
      const res = await apiRequest<SendPaymentLinkResponseDto>(
        `/invoices/${linkTarget.id}/send-payment-link`,
        {
          method: "POST",
          body: { channel: linkChannel },
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      setLinkTarget(null);
      showToast(
        L(
          locale,
          `Payment link queued via ${res.data.channel}`,
          `تم إرسال رابط الدفع عبر ${res.data.channel}`,
        ),
      );
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  return (
    <M3AppShell title={L(locale, "Invoices & Payments", "الفواتير والمدفوعات")} activePath="/billing">
      <div className="grid min-w-0 max-w-full gap-4">
        <M3StatsGrid
          items={[
            { label: L(locale, "Collected Payments", "التحصيلات"), value: formatMoney(collectedTotal), detail: L(locale, "Captured ledger total", "إجمالي المدفوعات المحصلة"), tone: "success" },
            { label: L(locale, "Open Balance", "رصيد مستحق"), value: formatMoney(openBalance), detail: L(locale, "Unsettled invoices", "فواتير غير مسددة"), tone: openBalance > 0 ? "warning" : "success" },
            { label: L(locale, "VAT Tax Total", "إجمالي ضريبة القيمة المضافة"), value: formatMoney(vatTotal), detail: L(locale, "Standard 15% & exempt 0%", "خاضع ١٥٪ ومعفى ٠٪"), tone: "primary" },
            { label: L(locale, "Tax Cleared", "فواتير معتمدة ضريبياً"), value: `${clearedCount} / ${invoices.length}`, detail: L(locale, "Official e-invoicing", "الفوترة الإلكترونية") },
          ]}
        />

        <div className="grid grid-cols-1 gap-2.5 @min-[520px]:flex @min-[520px]:flex-wrap @min-[520px]:items-center @min-[520px]:justify-between">
          <div className="flex flex-wrap gap-2">
            <Link href="/billing/refunds">
              <M3Button variant="outlined" icon="currency_exchange">
                {L(locale, "Refunds & Voids", "الاسترداد والإلغاء")}
              </M3Button>
            </Link>
            <Link href="/billing/pricing">
              <M3Button variant="tonal" icon="payments">
                {L(locale, "Pricing & Promos", "الأسعار والعروض")}
              </M3Button>
            </Link>
            <Link href="/billing/claims">
              <M3Button variant="outlined" icon="assignment">
                {L(locale, "Claims Queue", "المطالبات")}
              </M3Button>
            </Link>
          </div>

          <div className="min-w-[180px]">
            <M3Select
              label={L(locale, "Filter Status", "تصفية الحالة")}
              value={statusFilter}
              onChange={(e) => setStatusFilter(e.target.value)}
            >
              <option value="">{L(locale, "All statuses", "جميع الحالات")}</option>
              <option value="Issued">{L(locale, "Issued (Due)", "صادرة (مستحقة)")}</option>
              <option value="PartiallyPaid">{L(locale, "Partially Paid", "مدفوعة جزئياً")}</option>
              <option value="Paid">{L(locale, "Paid", "مدفوعة")}</option>
              <option value="Refunded">{L(locale, "Refunded", "مستردة")}</option>
              <option value="Voided">{L(locale, "Voided", "ملغاة")}</option>
            </M3Select>
          </div>
        </div>

        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading billing ledger…", "جارٍ تحميل سجل الفواتير…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadLedger()} />
        ) : (
          <M3ResponsiveTable
            ariaLabel={L(locale, "Invoices table", "جدول الفواتير")}
            emptyTitle={L(locale, "No invoices found", "لا توجد فواتير مطابقة")}
            emptyDetail={L(locale, "Issued clinic invoices and adjustments will appear here.", "ستظهر فواتير العيادة والإشعارات الضريبية هنا.")}
            columns={[
              L(locale, "Invoice", "الفاتورة"),
              L(locale, "Description", "البيان"),
              L(locale, "Total (incl. VAT)", "الإجمالي"),
              L(locale, "Status", "الحالة"),
              L(locale, "Actions", "إجراءات"),
            ]}
            rows={invoices.map((inv) => {
              const canPay =
                (inv.status === "Issued" || inv.status === "PartiallyPaid") &&
                inv.invoice_type !== "CreditNote" &&
                inv.patient_responsibility_amount > inv.amount_paid;
              const canVoid =
                (inv.status === "Draft" || inv.status === "Issued") && inv.amount_paid === 0;
              const canAdjust = inv.status !== "Draft" && inv.status !== "Voided";
              return {
                id: inv.id,
                cells: [
                  <span key={`no-${inv.id}`} className="flex flex-wrap items-center gap-1.5">
                    <span>{inv.invoice_number}</span>
                    {inv.invoice_type !== "SimplifiedTaxInvoice" && (
                      <M3Badge tone="neutral">{invoiceTypeLabel(inv.invoice_type, locale)}</M3Badge>
                    )}
                  </span>,
                  inv.items[0]?.description ?? invoiceTypeLabel(inv.invoice_type, locale),
                  `${formatMoney(inv.total_amount, inv.currency)} (${L(locale, "VAT", "الضريبة")} ${inv.vat_amount.toFixed(2)})`,
                  <span key={`st-${inv.id}`} className="flex flex-wrap items-center gap-1.5">
                    <M3StatusBadge status={inv.status === "Issued" ? "Due" : inv.status} locale={locale} />
                    <M3Badge tone="primary">{taxStatusLabel(inv.zatca_clearance_status, locale)}</M3Badge>
                  </span>,
                  <M3ActionMenu
                    key={`act-${inv.id}`}
                    ariaLabel={L(locale, `Actions for ${inv.invoice_number}`, `إجراءات ${inv.invoice_number}`)}
                    items={[
                      ...(canPay
                        ? [
                            { id: "pay", label: L(locale, "Capture / Retry Payment", "تحصيل / إعادة المحاولة"), icon: "check_circle" as const, onClick: () => void handleCaptureRetry(inv) },
                            { id: "link", label: L(locale, "Send Payment Link", "إرسال رابط الدفع"), icon: "send" as const, onClick: () => setLinkTarget(inv) },
                          ]
                        : []),
                      ...(canAdjust
                        ? [
                            { id: "note", label: L(locale, "Issue Credit / Debit Note", "إصدار إشعار دائن / مدين"), icon: "receipt" as const, onClick: () => setNoteTarget(inv) },
                            { id: "fee", label: L(locale, "Add Late / No-Show Fee", "إضافة رسوم تأخير / عدم حضور"), icon: "add" as const, onClick: () => setFeeTarget(inv) },
                          ]
                        : []),
                      { id: "pdf", label: L(locale, "Download Tax PDF", "تحميل الفاتورة PDF"), icon: "download" as const, onClick: () => void handleDownloadPdf(inv) },
                      ...(canVoid
                        ? [{ id: "void", label: L(locale, "Void Invoice", "إلغاء الفاتورة"), icon: "delete" as const, danger: true, onClick: () => setVoidTarget(inv) }]
                        : []),
                    ]}
                  />,
                ],
              };
            })}
          />
        )}
      </div>

      <M3BottomSheet open={noteTarget !== null} onClose={() => setNoteTarget(null)} title={L(locale, "Issue Tax Credit / Debit Note", "إصدار إشعار ضريبي دائن / مدين")}>
        <div className="grid gap-3">
          <M3Select label={L(locale, "Note Type", "نوع الإشعار")} value={noteType} onChange={(e) => setNoteType(e.target.value as "CreditNote" | "DebitNote")}>
            <option value="CreditNote">{L(locale, "Credit Note (Reduction)", "إشعار دائن (تخفيض)")}</option>
            <option value="DebitNote">{L(locale, "Debit Note (Additional Charge)", "إشعار مدين (رسوم إضافية)")}</option>
          </M3Select>
          <M3TextField label={L(locale, "Adjustment Amount (SAR)", "مبلغ التعديل (ر.س)")} type="number" min={1} value={noteAmount} onChange={(e) => setNoteAmount(e.target.value)} />
          <M3TextField label={L(locale, "Reason (min 5 chars)", "السبب")} value={noteReason} onChange={(e) => setNoteReason(e.target.value)} />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setNoteTarget(null)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button variant="filled" fullWidth disabled={busy || Number(noteAmount) <= 0 || noteReason.trim().length < 5} onClick={() => void handleIssueNote()}>
              {L(locale, "Issue Note", "إصدار الإشعار")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3BottomSheet open={feeTarget !== null} onClose={() => setFeeTarget(null)} title={L(locale, "Apply Late Cancel / No-Show Fee", "تطبيق رسوم تأخير / عدم حضور")}>
        <div className="grid gap-3">
          <M3Select label={L(locale, "Fee Type", "نوع الرسوم")} value={feeType} onChange={(e) => setFeeType(e.target.value as "LateCancelFee" | "NoShowFee")}>
            <option value="LateCancelFee">{L(locale, "Late Cancellation Fee", "رسوم إلغاء متأخر")}</option>
            <option value="NoShowFee">{L(locale, "No-Show Fee", "رسوم عدم حضور")}</option>
          </M3Select>
          <M3TextField label={L(locale, "Fee Amount (SAR)", "قيمة الرسوم (ر.س)")} type="number" min={1} value={feeAmount} onChange={(e) => setFeeAmount(e.target.value)} />
          <M3TextField label={L(locale, "Description", "الوصف")} value={feeDesc} onChange={(e) => setFeeDesc(e.target.value)} />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setFeeTarget(null)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button variant="filled" fullWidth disabled={busy || Number(feeAmount) <= 0 || !feeDesc.trim()} onClick={() => void handleAddFee()}>
              {L(locale, "Apply Fee", "تطبيق الرسوم")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3BottomSheet open={linkTarget !== null} onClose={() => setLinkTarget(null)} title={L(locale, "Send Checkout Payment Link", "إرسال رابط الدفع للمريض")}>
        <div className="grid gap-3">
          <M3Select label={L(locale, "Delivery Channel", "قناة الإرسال")} value={linkChannel} onChange={(e) => setLinkChannel(e.target.value as "Email" | "SMS" | "WhatsApp")}>
            <option value="Email">Email</option>
            <option value="SMS">SMS</option>
            <option value="WhatsApp">WhatsApp</option>
          </M3Select>
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setLinkTarget(null)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button variant="filled" fullWidth disabled={busy} onClick={() => void handleSendPaymentLink()}>
              {L(locale, "Send Link", "إرسال الرابط")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3Dialog
        open={voidTarget !== null}
        onClose={() => setVoidTarget(null)}
        icon="warning"
        destructive
        title={L(locale, "Void Unpaid Invoice?", "إلغاء الفاتورة غير المدفوعة؟")}
        confirmLabel={busy ? L(locale, "Voiding…", "جارٍ الإلغاء…") : L(locale, "Void Invoice", "تأكيد الإلغاء")}
        cancelLabel={L(locale, "Keep Open", "إبقاء مفتوحة")}
        onConfirm={() => void handleConfirmVoid()}
      >
        <div className="grid gap-3">
          <p>{L(locale, `Voiding ${voidTarget?.invoice_number ?? ""} permanently locks it and cannot be reversed.`, `إلغاء الفاتورة ${voidTarget?.invoice_number ?? ""} إجراء نهائي لا يمكن التراجع عنه.`)}</p>
          <M3TextField label={L(locale, "Void Reason (min 5 chars)", "سبب الإلغاء")} value={voidReason} onChange={(e) => setVoidReason(e.target.value)} />
        </div>
      </M3Dialog>
    </M3AppShell>
  );
}

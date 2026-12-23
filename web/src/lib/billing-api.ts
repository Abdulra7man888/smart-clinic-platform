export interface InvoiceItemDto {
  id: string;
  service_pricing_id: string | null;
  item_type: string;
  cpt_code: string | null;
  description: string;
  description_ar: string | null;
  quantity: number;
  unit_price: number;
  vat_rate: number;
  vat_amount: number;
  line_total: number;
}

export interface InvoiceDto {
  id: string;
  clinic_id: string;
  branch_id: string | null;
  patient_id: string;
  appointment_id: string | null;
  credit_note_for_invoice_id: string | null;
  invoice_type: "TaxInvoice" | "SimplifiedTaxInvoice" | "CreditNote" | "DebitNote";
  invoice_number: string;
  idempotency_key: string;
  status: "Draft" | "Issued" | "PartiallyPaid" | "Paid" | "Refunded" | "Voided";
  currency: string;
  subtotal_amount: number;
  discount_amount: number;
  taxable_amount: number;
  vat_rate_applied: number | null;
  vat_amount: number;
  total_amount: number;
  insurance_covered_amount: number;
  patient_responsibility_amount: number;
  amount_paid: number;
  amount_refunded: number;
  zatca_invoice_uuid: string | null;
  zatca_qr_tlv_base64: string | null;
  zatca_clearance_status: "Pending" | "Reported" | "Cleared" | "Rejected";
  issued_at: string | null;
  paid_at: string | null;
  voided_at: string | null;
  void_reason: string | null;
  items: InvoiceItemDto[];
}

export interface HybridPageMetaDto {
  limit?: number | null;
  has_more: boolean;
  next_cursor?: string | null;
  page?: number | null;
  per_page?: number | null;
  total_items?: number | null;
  total_pages?: number | null;
}

export interface InvoiceListResponseDto {
  data: InvoiceDto[];
  meta: HybridPageMetaDto;
}

export interface PaymentDto {
  id: string;
  clinic_id: string;
  invoice_id: string;
  patient_id: string;
  parent_payment_id: string | null;
  idempotency_key: string;
  payment_type: "Capture" | "PreAuthHold" | "Refund" | "InsuranceRemittance";
  payment_method: string;
  gateway_provider: string | null;
  gateway_transaction_id: string | null;
  amount: number;
  currency: string;
  status: "Pending" | "Authorized" | "Captured" | "Failed" | "Voided" | "Refunded";
  three_ds_redirect_url: string | null;
  failure_code: string | null;
  failure_message: string | null;
  refund_reason: string | null;
  processed_at: string | null;
}

export interface PaymentListResponseDto {
  data: PaymentDto[];
  meta: HybridPageMetaDto;
}

export interface ServicePricingDto {
  id: string;
  clinic_id: string;
  branch_id: string | null;
  department_id: string | null;
  doctor_id: string | null;
  service_code: string;
  service_name: string;
  service_name_ar: string | null;
  visit_type: "Video" | "AudioOnly" | "InPerson" | null;
  unit_price: number;
  currency: string;
  vat_category: "ExemptHealthcareCitizen" | "Standard15" | "ZeroRated";
  default_vat_rate: number;
  is_active: boolean;
}

export interface PromoCodeDto {
  id: string;
  clinic_id: string;
  code: string;
  description: string | null;
  discount_type: "Percentage" | "FixedAmount";
  discount_value: number;
  max_uses: number | null;
  current_uses: number;
  valid_from: string;
  valid_until: string | null;
  is_active: boolean;
}

export interface SubscriptionPlanDto {
  id: string;
  clinic_id: string;
  code: string;
  name: string;
  name_ar: string | null;
  description: string | null;
  plan_type: "MonthlyMembership" | "MultiVisitPackage";
  price: number;
  currency: string;
  billing_interval_days: number | null;
  included_visits_count: number | null;
  included_visit_types: Array<"Video" | "AudioOnly" | "InPerson">;
  vat_rate: number;
  is_active: boolean;
}

export interface PatientSubscriptionDto {
  id: string;
  clinic_id: string;
  patient_id: string;
  subscription_plan_id: string;
  status: "Active" | "PastDue" | "Paused" | "Cancelled" | "Expired" | "Exhausted";
  remaining_visits: number | null;
  current_period_start: string;
  current_period_end: string;
  auto_renew: boolean;
}

export interface EnrollSubscriptionResponseDto {
  subscription: PatientSubscriptionDto;
  invoice: InvoiceDto;
}

export interface SavedPaymentMethodDto {
  id: string;
  gateway_provider: string;
  method_type: string;
  card_brand: string | null;
  last4: string | null;
  exp_month: number | null;
  exp_year: number | null;
  cardholder_name: string | null;
  is_default: boolean;
  is_active: boolean;
}

export interface PresignedDownloadDto {
  download_url: string;
  expires_at: string;
  content_type: string | null;
}

export interface SendPaymentLinkResponseDto {
  queued: boolean;
  channel: "Email" | "SMS" | "WhatsApp";
  invoice_id: string;
  outbox_event_id: string;
}

export function makeIdempotencyKey(prefix: string): string {
  const rand =
    typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
      ? crypto.randomUUID()
      : `${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
  return `${prefix}:${rand}`;
}

export function formatMoney(amount: number, currency = "SAR"): string {
  return `${amount.toFixed(2)} ${currency.trim() || "SAR"}`;
}

export function invoiceTypeLabel(
  type: InvoiceDto["invoice_type"],
  locale: "en" | "ar",
): string {
  const ar = locale === "ar";
  switch (type) {
    case "CreditNote":
      return ar ? "إشعار دائن" : "Credit Note";
    case "DebitNote":
      return ar ? "إشعار مدين" : "Debit Note";
    case "TaxInvoice":
      return ar ? "فاتورة ضريبية" : "Tax Invoice";
    default:
      return ar ? "فاتورة مبسطة" : "Simplified Invoice";
  }
}

export function taxStatusLabel(
  status: InvoiceDto["zatca_clearance_status"],
  locale: "en" | "ar",
): string {
  const ar = locale === "ar";
  switch (status) {
    case "Cleared":
      return ar ? "معتمدة ضريبياً" : "Tax Cleared";
    case "Reported":
      return ar ? "مُبلّغة ضريبياً" : "Tax Reported";
    case "Rejected":
      return ar ? "مرفوضة ضريبياً" : "Tax Rejected";
    default:
      return ar ? "بانتظار الاعتماد" : "Pending Tax";
  }
}

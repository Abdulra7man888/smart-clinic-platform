"use client";

import React, { useState } from "react";
import {
  M3ActionMenu,
  M3Badge,
  M3BarTrendChart,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3Dialog,
  M3ResponsiveTable,
  M3Row,
  M3SafetyBanner,
  M3StatsGrid,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

interface RefundQueueItem {
  id: string;
  invoice: string;
  patient: string;
  amount: string;
  reason: string;
  status: "Pending" | "Refunded";
}

interface PricingItem {
  id: string;
  name: string;
  code: string;
  feeSar: number;
  status: "Active" | "Voided";
}

function downloadCsv(filename: string, csv: string) {
  const url = URL.createObjectURL(new Blob([csv], { type: "text/csv;charset=utf-8;" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function BillingRefundsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [items, setItems] = useState<RefundQueueItem[]>([
    {
      id: "rf-1",
      invoice: "INV-2026-1039",
      patient: "Sara Al-Mansour",
      amount: "287.50 SAR",
      reason: "Cancelled > 24h before visit · Refund to Mada •••• 4821",
      status: "Pending",
    },
  ]);
  const [confirmItem, setConfirmItem] = useState<RefundQueueItem | null>(null);
  const [auditReason, setAuditReason] = useState("Approved per 24-hour cancellation policy");

  return (
    <M3AppShell title={L(locale, "Refunds & Voids", "الاسترداد والإلغاء")} activePath="/billing">
      <div className="grid gap-4">
        <M3SafetyBanner
          variant="warning"
          title={L(locale, "Dual-Control Refund Audit", "تدقيق عمليات الاسترداد")}
          description={L(locale, "All refunds and official credit notes are permanently logged with a reason code.", "تُسجل جميع عمليات الاسترداد والإشعارات الدائنة في سجل التدقيق.")}
        />

        {items.map((item) => (
          <M3Row
            key={item.id}
            icon="receipt"
            title={`${item.invoice} · ${item.patient} (${item.amount})`}
            detail={item.reason}
            status={<M3StatusBadge status={item.status} locale={locale} />}
            actions={
              item.status === "Pending" ? (
                <M3Button variant="filled" icon="currency_exchange" onClick={() => setConfirmItem(item)}>
                  {L(locale, "Issue Refund", "تنفيذ الاسترداد")}
                </M3Button>
              ) : undefined
            }
          />
        ))}
      </div>

      <M3Dialog
        open={confirmItem !== null}
        onClose={() => setConfirmItem(null)}
        icon="currency_exchange"
        destructive
        title={L(locale, "Confirm Refund Issuance?", "تأكيد تنفيذ الاسترداد؟")}
        confirmLabel={L(locale, `Refund ${confirmItem?.amount ?? ""}`, `استرداد ${confirmItem?.amount ?? ""}`)}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => {
          if (!confirmItem) return;
          const target = confirmItem;
          setItems((prev) =>
            prev.map((x) =>
              x.id === target.id ? { ...x, status: "Refunded", reason: `${x.reason} · ${auditReason}` } : x,
            ),
          );
          setConfirmItem(null);
          showToast(L(locale, `Refund ${target.amount} issued for ${target.invoice}`, `تم استرداد ${target.amount} للفاتورة ${target.invoice}`));
        }}
      >
        <div className="grid gap-3">
          <p>
            {L(
              locale,
              `Return ${confirmItem?.amount} to ${confirmItem?.patient} for ${confirmItem?.invoice}? This action cannot be reversed.`,
              `إرجاع ${confirmItem?.amount} إلى ${confirmItem?.patient} للفاتورة ${confirmItem?.invoice}؟ لا يمكن التراجع عن هذا الإجراء.`,
            )}
          </p>
          <M3TextField
            label={L(locale, "Audit Reason", "سبب الاسترداد")}
            value={auditReason}
            onChange={(e) => setAuditReason(e.target.value)}
          />
        </div>
      </M3Dialog>
    </M3AppShell>
  );
}

export function BillingReportsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();

  return (
    <M3AppShell title={L(locale, "VAT & Payouts", "الضريبة والمستحقات")} activePath="/billing/reports">
      <div className="grid gap-4">
        <M3StatsGrid
          items={[
            { label: L(locale, "Gross Revenue (Q4)", "إجمالي الإيرادات"), value: "428,900 SAR", detail: "3 branches", tone: "primary" },
            { label: L(locale, "VAT Collected (15%)", "ضريبة القيمة المضافة"), value: "64,335 SAR", detail: "15% standard rate", tone: "warning" },
            { label: L(locale, "Doctor Payouts", "مستحقات الأطباء"), value: "214,450 SAR", detail: "18 clinicians", tone: "success" },
            { label: L(locale, "Refund Rate", "نسبة الاسترداد"), value: "1.4%", detail: "Healthy threshold" },
          ]}
        />

        <M3BarTrendChart
          title={L(locale, "Monthly Revenue Trend (SAR)", "اتجاه الإيرادات الشهرية (ر.س)")}
          subtitle={L(locale, "Last 6 months · Thousands SAR", "آخر ٦ أشهر · آلاف الريالات")}
          tone="success"
          points={[
            { label: "Jul", value: 112, displayValue: "112k" },
            { label: "Aug", value: 126, displayValue: "126k" },
            { label: "Sep", value: 134, displayValue: "134k" },
            { label: "Oct", value: 138, displayValue: "138k" },
            { label: "Nov", value: 144, displayValue: "144k" },
            { label: "Dec", value: 147, displayValue: "147k" },
          ]}
        />

        <M3Card variant="outlined" title={L(locale, "Exportable Financial Ledgers", "كشوفات قابلة للتصدير")} aside={<M3Badge tone="primary">Tax Ready</M3Badge>}>
          <div className="grid gap-2.5">
            <M3Row
              icon="download"
              title="Q4-2026 VAT Return Summary (CSV)"
              detail={L(locale, "Includes standard & exempt Saudi citizen health services", "يشمل الخدمات الخاضعة والمعفاة من الضريبة")}
              actions={
                <M3Button
                  variant="tonal"
                  icon="download"
                  onClick={() => {
                    downloadCsv("q4-2026-vat-return.csv", "Period,Gross_SAR,VAT_15_SAR\nQ4-2026,428900,64335\n");
                    showToast(L(locale, "Exported VAT Return CSV", "تم تصدير تقرير الضريبة (CSV)"));
                  }}
                >
                  {L(locale, "Download CSV", "تحميل CSV")}
                </M3Button>
              }
            />
            <M3Row
              icon="download"
              title="Monthly Clinician Settlement Batch (CSV)"
              detail={L(locale, "Split by branch, visit type, and commission tier", "مفصل حسب الفرع ونوع الزيارة ونسبة الطبيب")}
              actions={
                <M3Button
                  variant="outlined"
                  icon="download"
                  onClick={() => {
                    downloadCsv("clinician-payouts.csv", "Doctor,Visits,Net_SAR\nDr. Omar Hassan,142,31240\n");
                    showToast(L(locale, "Exported Clinician Payouts CSV", "تم تصدير كشف المستحقات (CSV)"));
                  }}
                >
                  {L(locale, "Download CSV", "تحميل CSV")}
                </M3Button>
              }
            />
          </div>
        </M3Card>
      </div>
    </M3AppShell>
  );
}

export function BillingPricingScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [catalog, setCatalog] = useState<PricingItem[]>([
    { id: "s1", name: "Cardiology Video Consultation", code: "CPT-99214", feeSar: 250, status: "Active" },
    { id: "s2", name: "In-Person Specialist Follow-Up", code: "CPT-99213", feeSar: 300, status: "Active" },
    { id: "s3", name: "Written Message Follow-Up", code: "CPT-99421", feeSar: 95, status: "Active" },
  ]);
  const [sheetOpen, setSheetOpen] = useState(false);
  const [editing, setEditing] = useState<PricingItem | null>(null);
  const [name, setName] = useState("");
  const [code, setCode] = useState("");
  const [fee, setFee] = useState("");
  const [deleteTarget, setDeleteTarget] = useState<PricingItem | null>(null);

  const openCreate = () => {
    setEditing(null);
    setName("");
    setCode("");
    setFee("200");
    setSheetOpen(true);
  };

  const openEdit = (item: PricingItem) => {
    setEditing(item);
    setName(item.name);
    setCode(item.code);
    setFee(String(item.feeSar));
    setSheetOpen(true);
  };

  const saveService = () => {
    const feeVal = Number(fee);
    if (!name.trim() || !code.trim() || !Number.isFinite(feeVal) || feeVal <= 0) return;
    if (editing) {
      setCatalog((prev) =>
        prev.map((x) => (x.id === editing.id ? { ...x, name: name.trim(), code: code.trim(), feeSar: feeVal } : x)),
      );
      showToast(L(locale, "Service price updated", "تم تحديث سعر الخدمة"));
    } else {
      setCatalog((prev) => [
        { id: `s-${Date.now()}`, name: name.trim(), code: code.trim(), feeSar: feeVal, status: "Active" },
        ...prev,
      ]);
      showToast(L(locale, "New service added to price list", "تمت إضافة الخدمة لجدول الأسعار"));
    }
    setSheetOpen(false);
  };

  return (
    <M3AppShell title={L(locale, "Service Pricing & Plans", "الأسعار والباقات")} activePath="/billing/pricing">
      <div className="grid gap-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <p className="text-body-md text-on-surface-variant">
            {L(locale, "Manage clinic consultation fees, procedure codes, and active packages.", "أدر رسوم الاستشارات ورموز الخدمات والباقات النشطة.")}
          </p>
          <M3Button variant="filled" icon="add" onClick={openCreate}>
            {L(locale, "Add Service", "إضافة خدمة")}
          </M3Button>
        </div>

        <M3ResponsiveTable
          ariaLabel={L(locale, "Service pricing catalog", "جدول الأسعار")}
          columns={[L(locale, "Service", "الخدمة"), L(locale, "Code", "الرمز"), L(locale, "Fee (SAR)", "الرسوم"), L(locale, "Status", "الحالة"), L(locale, "Actions", "إجراءات")]}
          rows={catalog.map((s) => ({
            id: s.id,
            cells: [
              s.name,
              s.code,
              `${s.feeSar.toFixed(2)} SAR`,
              <M3StatusBadge key={`st-${s.id}`} status={s.status} locale={locale} />,
              <M3ActionMenu
                key={`act-${s.id}`}
                ariaLabel={L(locale, `Actions for ${s.name}`, `إجراءات ${s.name}`)}
                items={[
                  { id: "edit", label: L(locale, "Edit Service", "تعديل الخدمة"), icon: "edit", onClick: () => openEdit(s) },
                  { id: "delete", label: L(locale, "Delete Service", "حذف الخدمة"), icon: "delete", danger: true, onClick: () => setDeleteTarget(s) },
                ]}
              />,
            ],
          }))}
        />
      </div>

      <M3BottomSheet
        open={sheetOpen}
        onClose={() => setSheetOpen(false)}
        title={editing ? L(locale, "Edit Service Price", "تعديل سعر الخدمة") : L(locale, "Add Billable Service", "إضافة خدمة جديدة")}
      >
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Service Name", "اسم الخدمة")} value={name} onChange={(e) => setName(e.target.value)} />
          <M3TextField label={L(locale, "Billing Code", "رمز الخدمة")} value={code} onChange={(e) => setCode(e.target.value)} placeholder="CPT-99215" />
          <M3TextField label={L(locale, "Base Fee (SAR)", "الرسوم الأساسية (ر.س)")} type="number" min={1} value={fee} onChange={(e) => setFee(e.target.value)} />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setSheetOpen(false)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button variant="filled" fullWidth disabled={!name.trim() || !code.trim() || Number(fee) <= 0} onClick={saveService}>
              {L(locale, "Save Service", "حفظ الخدمة")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3Dialog
        open={deleteTarget !== null}
        onClose={() => setDeleteTarget(null)}
        icon="delete"
        destructive
        title={L(locale, "Delete Service?", "حذف الخدمة؟")}
        confirmLabel={L(locale, "Delete", "حذف")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => {
          if (!deleteTarget) return;
          const removed = deleteTarget;
          setCatalog((prev) => prev.filter((x) => x.id !== removed.id));
          setDeleteTarget(null);
          showToast({
            message: L(locale, `Deleted ${removed.name}`, `تم حذف ${removed.name}`),
            actionLabel: L(locale, "Undo", "تراجع"),
            onAction: () => setCatalog((prev) => [removed, ...prev]),
          });
        }}
      >
        <p>{L(locale, `Remove "${deleteTarget?.name}" (${deleteTarget?.code}) from the active price list?`, `هل تريد إزالة "${deleteTarget?.name}" من جدول الأسعار؟`)}</p>
      </M3Dialog>
    </M3AppShell>
  );
}

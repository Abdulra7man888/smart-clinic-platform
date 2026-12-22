"use client";

import React, { useState } from "react";
import Link from "next/link";
import {
  M3ActionMenu,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3Dialog,
  M3ResponsiveTable,
  M3Row,
  M3StatsGrid,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

export {
  BillingPricingScreen,
  BillingRefundsScreen,
  BillingReportsScreen,
} from "./BillingOperationsScreens";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

interface BillingInvoice {
  id: string;
  patient: string;
  service: string;
  subtotalSar: number;
  status: "Paid" | "Due" | "Partially Paid" | "Voided";
}

interface ClaimItem {
  id: string;
  insurer: string;
  patient: string;
  amount: string;
  status: "Pending" | "Paid" | "Failed";
  note?: string;
}

export function BillingInvoicesScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [invoices, setInvoices] = useState<BillingInvoice[]>([
    { id: "INV-2026-1042", patient: "Sara Al-Mansour", service: "Cardiology Video Visit", subtotalSar: 250, status: "Paid" },
    { id: "INV-2026-1043", patient: "Faisal Al-Qahtani", service: "Specialist Consultation", subtotalSar: 300, status: "Due" },
    { id: "INV-2026-1044", patient: "Nadia Al-Mutairi", service: "Follow-Up Visit + Lab", subtotalSar: 200, status: "Partially Paid" },
  ]);
  const [createOpen, setCreateOpen] = useState(false);
  const [patient, setPatient] = useState("");
  const [service, setService] = useState("Specialist Consultation");
  const [subtotal, setSubtotal] = useState("250");
  const [voidTarget, setVoidTarget] = useState<BillingInvoice | null>(null);

  const openBalance = invoices
    .filter((i) => i.status === "Due" || i.status === "Partially Paid")
    .reduce((sum, i) => sum + i.subtotalSar * 1.15, 0);

  const createInvoice = () => {
    const base = Number(subtotal);
    if (!patient.trim() || !service.trim() || !Number.isFinite(base) || base <= 0) return;
    const id = `INV-2026-${Math.floor(1100 + Math.random() * 8900)}`;
    setInvoices((prev) => [{ id, patient: patient.trim(), service: service.trim(), subtotalSar: base, status: "Due" }, ...prev]);
    setPatient("");
    setCreateOpen(false);
    showToast(L(locale, `Created invoice ${id}`, `تم إنشاء الفاتورة ${id}`));
  };

  return (
    <M3AppShell title={L(locale, "Invoices & Payments", "الفواتير والمدفوعات")} activePath="/billing">
      <div className="grid gap-4">
        <M3StatsGrid
          items={[
            { label: L(locale, "Collected Today", "التحصيل اليوم"), value: "14,820 SAR", detail: "Mada / Apple Pay / Cash", tone: "success" },
            { label: L(locale, "Open Balance", "رصيد مستحق"), value: `${openBalance.toFixed(0)} SAR`, detail: L(locale, "Unsettled invoices", "فواتير غير مسددة"), tone: openBalance > 0 ? "warning" : "success" },
            { label: L(locale, "VAT Tax (15%)", "ضريبة القيمة المضافة ١٥٪"), value: "2,223 SAR", detail: "Official e-invoicing", tone: "primary" },
            { label: L(locale, "Claims Pending", "مطالبات معلّقة"), value: 12, detail: "Insurance queue" },
          ]}
        />

        <div className="grid grid-cols-1 gap-2.5 @min-[520px]:flex @min-[520px]:flex-wrap @min-[520px]:items-center">
          <M3Button variant="filled" icon="add" onClick={() => setCreateOpen(true)}>
            {L(locale, "Create Invoice", "إنشاء فاتورة")}
          </M3Button>
          <Link href="/billing/refunds" className="contents @min-[520px]:block">
            <M3Button variant="outlined" icon="currency_exchange" className="w-full @min-[520px]:w-auto">
              {L(locale, "Refunds & Voids", "الاسترداد والإلغاء")}
            </M3Button>
          </Link>
          <Link href="/billing/claims" className="contents @min-[520px]:block">
            <M3Button variant="tonal" icon="assignment" className="w-full @min-[520px]:w-auto">
              {L(locale, "Claims Queue", "المطالبات")}
            </M3Button>
          </Link>
        </div>

        <M3ResponsiveTable
          ariaLabel={L(locale, "Invoices table", "جدول الفواتير")}
          columns={[L(locale, "Invoice", "الفاتورة"), L(locale, "Patient & Service", "المريض والخدمة"), L(locale, "Total (incl. VAT)", "الإجمالي"), L(locale, "Status", "الحالة"), L(locale, "Actions", "إجراءات")]}
          rows={invoices.map((inv) => {
            const vat = inv.subtotalSar * 0.15;
            const total = inv.subtotalSar + vat;
            return {
              id: inv.id,
              cells: [
                inv.id,
                `${inv.patient} · ${inv.service}`,
                `${total.toFixed(2)} SAR (VAT ${vat.toFixed(2)})`,
                <M3StatusBadge key={`st-${inv.id}`} status={inv.status} locale={locale} />,
                inv.status !== "Paid" && inv.status !== "Voided" ? (
                  <M3ActionMenu
                    key={`act-${inv.id}`}
                    ariaLabel={L(locale, `Actions for ${inv.id}`, `إجراءات ${inv.id}`)}
                    items={[
                      {
                        id: "pay",
                        label: L(locale, "Mark Paid", "تسجيل الدفع"),
                        icon: "check_circle",
                        onClick: () => {
                          setInvoices((prev) => prev.map((x) => (x.id === inv.id ? { ...x, status: "Paid" } : x)));
                          showToast(L(locale, `Marked ${inv.id} as Paid`, `تم تسجيل سداد ${inv.id}`));
                        },
                      },
                      {
                        id: "void",
                        label: L(locale, "Void Invoice", "إلغاء الفاتورة"),
                        icon: "delete",
                        danger: true,
                        onClick: () => setVoidTarget(inv),
                      },
                    ]}
                  />
                ) : (
                  "—"
                ),
              ],
            };
          })}
        />
      </div>

      <M3BottomSheet open={createOpen} onClose={() => setCreateOpen(false)} title={L(locale, "Create Manual Invoice", "إنشاء فاتورة جديدة")}>
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Patient Name", "اسم المريض")} value={patient} onChange={(e) => setPatient(e.target.value)} />
          <M3TextField label={L(locale, "Service / Procedure", "الخدمة الطبية")} value={service} onChange={(e) => setService(e.target.value)} />
          <M3TextField
            label={L(locale, "Base Fee (SAR, before 15% VAT)", "الرسوم الأساسية قبل الضريبة")}
            type="number"
            min={1}
            value={subtotal}
            onChange={(e) => setSubtotal(e.target.value)}
            helperText={
              Number(subtotal) > 0
                ? `${L(locale, "Total with 15% VAT:", "الإجمالي شامل الضريبة:")} ${(Number(subtotal) * 1.15).toFixed(2)} SAR`
                : undefined
            }
          />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setCreateOpen(false)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button variant="filled" fullWidth disabled={!patient.trim() || !service.trim() || Number(subtotal) <= 0} onClick={createInvoice}>
              {L(locale, "Issue Invoice", "إصدار الفاتورة")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3Dialog
        open={voidTarget !== null}
        onClose={() => setVoidTarget(null)}
        icon="warning"
        destructive
        title={L(locale, "Void Invoice?", "إلغاء الفاتورة؟")}
        confirmLabel={L(locale, "Void Invoice", "تأكيد الإلغاء")}
        cancelLabel={L(locale, "Keep Open", "إبقاء مفتوحة")}
        onConfirm={() => {
          if (!voidTarget) return;
          const id = voidTarget.id;
          setInvoices((prev) => prev.map((x) => (x.id === id ? { ...x, status: "Voided" } : x)));
          setVoidTarget(null);
          showToast(L(locale, `Invoice ${id} voided and logged`, `تم إلغاء الفاتورة ${id} وتوثيقها`));
        }}
      >
        <p>
          {L(
            locale,
            `Voiding ${voidTarget?.id} for ${voidTarget?.patient} creates an official credit entry and cannot be reopened.`,
            `إلغاء الفاتورة ${voidTarget?.id} للمريض ${voidTarget?.patient} يُصدر قيدًا دائنًا رسميًا ولا يمكن إعادة فتحها.`,
          )}
        </p>
      </M3Dialog>
    </M3AppShell>
  );
}

export function BillingEligibilityScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [policyNo, setPolicyNo] = useState("BP-884102");
  const [checked, setChecked] = useState(true);

  return (
    <M3AppShell title={L(locale, "Insurance Eligibility", "أهلية التأمين")} activePath="/billing/eligibility">
      <div className="grid gap-4 @min-[760px]:grid-cols-2">
        <M3Card variant="outlined" title={L(locale, "Check Member Policy", "فحص وثيقة المستفيد")}>
          <div className="grid gap-3">
            <M3TextField
              label={L(locale, "Policy / National ID Number", "رقم الوثيقة / الهوية")}
              value={policyNo}
              onChange={(e) => setPolicyNo(e.target.value)}
              errorText={!policyNo.trim() ? L(locale, "Enter a policy or ID number", "أدخل رقم الوثيقة أو الهوية") : undefined}
            />
            <M3Button
              variant="filled"
              icon="verified_user"
              disabled={!policyNo.trim()}
              onClick={() => {
                setChecked(true);
                showToast(L(locale, `Verified eligibility for ${policyNo}`, `تم التحقق من الأهلية للوثيقة ${policyNo}`));
              }}
            >
              {L(locale, "Run Eligibility Check", "التحقق من الأهلية")}
            </M3Button>
          </div>
        </M3Card>

        {checked && (
          <M3Card variant="outlined" title={L(locale, "Eligibility Result", "نتيجة الأهلية")} aside={<M3StatusBadge status="Active" locale={locale} />}>
            <div className="grid gap-2.5">
              <M3Row icon="verified_user" title="Bupa Arabia · Gold Network" detail={`Policy ${policyNo} · Co-pay 20% (Cap 100 SAR)`} />
              <M3Row icon="check_circle" title={L(locale, "Telemedicine Covered", "تغطية الاستشارات عن بُعد")} detail={L(locale, "No pre-approval required for routine consults", "لا يتطلب موافقة مسبقة للزيارات الاعتيادية")} />
            </div>
          </M3Card>
        )}
      </div>
    </M3AppShell>
  );
}

export function BillingClaimsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [claims, setClaims] = useState<ClaimItem[]>([
    { id: "CLM-4410", insurer: "Bupa Arabia", patient: "Sara Al-Mansour", amount: "230.00 SAR", status: "Pending" },
    { id: "CLM-4412", insurer: "MedGulf", patient: "Nadia Al-Mutairi", amount: "310.00 SAR", status: "Failed", note: "Missing diagnosis attachment" },
    { id: "CLM-4411", insurer: "Tawuniya", patient: "Faisal Al-Qahtani", amount: "410.00 SAR", status: "Paid" },
  ]);
  const [appealTarget, setAppealTarget] = useState<ClaimItem | null>(null);
  const [appealNote, setAppealNote] = useState("");

  return (
    <M3AppShell title={L(locale, "Claims Queue", "قائمة المطالبات")} activePath="/billing/claims">
      <M3ResponsiveTable
        ariaLabel={L(locale, "Claims queue", "قائمة المطالبات")}
        columns={[L(locale, "Claim ID", "رقم المطالبة"), L(locale, "Insurer & Patient", "التأمين والمريض"), L(locale, "Amount", "المبلغ"), L(locale, "Status", "الحالة"), L(locale, "Action", "إجراء")]}
        rows={claims.map((c) => ({
          id: c.id,
          cells: [
            c.id,
            `${c.insurer} · ${c.patient}${c.note ? ` (${c.note})` : ""}`,
            c.amount,
            <M3StatusBadge key={`st-${c.id}`} status={c.status} locale={locale} />,
            c.status === "Pending" ? (
              <M3Button
                key={`sb-${c.id}`}
                variant="text"
                onClick={() => {
                  setClaims((prev) => prev.map((x) => (x.id === c.id ? { ...x, status: "Paid" } : x)));
                  showToast(L(locale, `Submitted claim ${c.id}`, `تم إرسال المطالبة ${c.id}`));
                }}
              >
                {L(locale, "Submit Batch", "إرسال")}
              </M3Button>
            ) : c.status === "Failed" ? (
              <M3Button
                key={`ap-${c.id}`}
                variant="tonal"
                onClick={() => {
                  setAppealTarget(c);
                  setAppealNote("Attached signed clinical note and ICD-10 justification");
                }}
              >
                {L(locale, "Appeal", "اعتراض وإعادة إرسال")}
              </M3Button>
            ) : (
              "—"
            ),
          ],
        }))}
      />

      <M3BottomSheet
        open={appealTarget !== null}
        onClose={() => setAppealTarget(null)}
        title={L(locale, `Appeal Rejected Claim ${appealTarget?.id ?? ""}`, `إعادة تقديم المطالبة ${appealTarget?.id ?? ""}`)}
      >
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Supporting Note / Correction", "ملاحظة التصحيح والمرفقات")} value={appealNote} onChange={(e) => setAppealNote(e.target.value)} />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setAppealTarget(null)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button
              variant="filled"
              fullWidth
              disabled={!appealNote.trim()}
              onClick={() => {
                if (!appealTarget) return;
                const id = appealTarget.id;
                setClaims((prev) =>
                  prev.map((x) => (x.id === id ? { ...x, status: "Pending", note: appealNote.trim() } : x)),
                );
                setAppealTarget(null);
                showToast(L(locale, `Claim ${id} resubmitted for review`, `تمت إعادة إرسال المطالبة ${id} للمراجعة`));
              }}
            >
              {L(locale, "Resubmit Claim", "إعادة إرسال")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>
    </M3AppShell>
  );
}

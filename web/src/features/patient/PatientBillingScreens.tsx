"use client";

import React, { useState } from "react";
import Link from "next/link";
import {
  M3ActionMenu,
  M3Badge,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3Dialog,
  M3ResponsiveTable,
  M3Row,
  M3Select,
  M3StatsGrid,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { L, PatientShell } from "./patient-shared";

interface PatientInvoice {
  id: string;
  service: string;
  totalSar: number;
  status: "Paid" | "Due";
}

interface SavedCard {
  id: string;
  brand: string;
  last4: string;
  expiry: string;
  isDefault: boolean;
}

export function PatientBillingInvoicesScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [invoices, setInvoices] = useState<PatientInvoice[]>([
    { id: "INV-2026-1049", service: "Follow-Up Video Consultation", totalSar: 172.5, status: "Due" },
    { id: "INV-2026-1042", service: "Cardiology Video Visit", totalSar: 287.5, status: "Paid" },
    { id: "INV-2026-0988", service: "Cholesterol & Blood Sugar Lab", totalSar: 172.5, status: "Paid" },
  ]);
  const [paying, setPaying] = useState<PatientInvoice | null>(null);

  const dueTotal = invoices
    .filter((i) => i.status === "Due")
    .reduce((acc, i) => acc + i.totalSar, 0);

  const downloadReceipt = (inv: PatientInvoice) => {
    const content = `Al-Shifa Smart Clinic — Official Tax Receipt\nInvoice: ${inv.id}\nService: ${inv.service}\nTotal (incl. 15% VAT): ${inv.totalSar.toFixed(2)} SAR\nStatus: ${inv.status}\n`;
    const url = URL.createObjectURL(new Blob([content], { type: "text/plain" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = `${inv.id}.txt`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    showToast(L(locale, `Downloaded receipt ${inv.id}`, `تم تحميل إيصال ${inv.id}`));
  };

  return (
    <PatientShell activePath="/patient/billing/invoices" title={L(locale, "Billing & Invoices", "الفواتير والمدفوعات")}>
      <div className="grid gap-4">
        <M3StatsGrid
          items={[
            {
              label: L(locale, "Balance Due", "المبلغ المستحق"),
              value: `${dueTotal.toFixed(2)} SAR`,
              detail: dueTotal === 0 ? L(locale, "All invoices paid", "جميع الفواتير مسددة") : L(locale, "Ready for instant checkout", "جاهزة للدفع الفوري"),
              tone: dueTotal === 0 ? "success" : "warning",
            },
            { label: L(locale, "Insurance Coverage", "تغطية التأمين"), value: "80%", detail: "Bupa Arabia · Gold" },
            { label: L(locale, "Invoices This Year", "فواتير هذا العام"), value: invoices.length, detail: L(locale, "Official tax receipts", "إيصالات ضريبية معتمدة"), tone: "primary" },
            { label: L(locale, "Saved Payment Methods", "وسائل الدفع المحفوظة"), value: 2, detail: "Mada & Apple Pay" },
          ]}
        />
        <div className="flex flex-wrap justify-start gap-2">
          <Link href="/patient/billing/methods">
            <M3Button variant="tonal" icon="verified_user">
              {L(locale, "Manage Insurance & Cards", "إدارة التأمين والبطاقات")}
            </M3Button>
          </Link>
        </div>
        <M3ResponsiveTable
          ariaLabel={L(locale, "Patient invoices", "فواتير المريض")}
          columns={[
            L(locale, "Invoice #", "رقم الفاتورة"),
            L(locale, "Service", "الخدمة"),
            L(locale, "Total (incl. 15% VAT)", "الإجمالي شامل الضريبة"),
            L(locale, "Status", "الحالة"),
            L(locale, "Action", "إجراء"),
          ]}
          rows={invoices.map((inv) => ({
            id: inv.id,
            cells: [
              inv.id,
              inv.service,
              `${inv.totalSar.toFixed(2)} SAR`,
              <M3StatusBadge key={`st-${inv.id}`} status={inv.status} locale={locale} />,
              inv.status === "Due" ? (
                <M3Button key={`pay-${inv.id}`} variant="filled" onClick={() => setPaying(inv)}>
                  {L(locale, "Pay Now", "ادفع الآن")}
                </M3Button>
              ) : (
                <M3Button key={`dl-${inv.id}`} variant="text" icon="download" onClick={() => downloadReceipt(inv)}>
                  {L(locale, "Receipt", "الإيصال")}
                </M3Button>
              ),
            ],
          }))}
        />

        <M3Dialog
          open={paying !== null}
          onClose={() => setPaying(null)}
          icon="payments"
          title={L(locale, "Confirm Payment", "تأكيد الدفع")}
          confirmLabel={L(locale, `Pay ${paying?.totalSar.toFixed(2) ?? ""} SAR`, `دفع ${paying?.totalSar.toFixed(2) ?? ""} ر.س`)}
          cancelLabel={L(locale, "Cancel", "إلغاء")}
          onConfirm={() => {
            if (!paying) return;
            const id = paying.id;
            setInvoices((prev) => prev.map((x) => (x.id === id ? { ...x, status: "Paid" } : x)));
            setPaying(null);
            showToast(L(locale, `Invoice ${id} paid successfully`, `تم سداد الفاتورة ${id} بنجاح`));
          }}
        >
          <p>
            {L(
              locale,
              `Pay ${paying?.totalSar.toFixed(2)} SAR for "${paying?.service}" using default card Mada •••• 4821?`,
              `هل تريد دفع ${paying?.totalSar.toFixed(2)} ر.س مقابل "${paying?.service}" عبر البطاقة الافتراضية مدى •••• 4821؟`,
            )}
          </p>
        </M3Dialog>
      </div>
    </PatientShell>
  );
}

export function PatientPaymentMethodsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [cards, setCards] = useState<SavedCard[]>([
    { id: "c1", brand: "Mada", last4: "4821", expiry: "08/28", isDefault: true },
    { id: "c2", brand: "Visa", last4: "9042", expiry: "11/27", isDefault: false },
  ]);
  const [insurance, setInsurance] = useState({
    provider: "Bupa Arabia",
    tier: "Gold Network",
    policyNumber: "BP-884102",
    copay: "20% (max 100 SAR)",
  });

  const [addCardOpen, setAddCardOpen] = useState(false);
  const [cardBrand, setCardBrand] = useState("Mada");
  const [cardLast4, setCardLast4] = useState("");
  const [cardExpiry, setCardExpiry] = useState("12/29");
  const [deleteCard, setDeleteCard] = useState<SavedCard | null>(null);

  const [editInsOpen, setEditInsOpen] = useState(false);
  const [insDraft, setInsDraft] = useState(insurance);

  const setDefaultCard = (id: string) => {
    setCards((prev) => prev.map((c) => ({ ...c, isDefault: c.id === id })));
    showToast(L(locale, "Default payment card updated", "تم تحديث البطاقة الافتراضية"));
  };

  const confirmDeleteCard = () => {
    if (!deleteCard) return;
    const removed = deleteCard;
    setCards((prev) => prev.filter((c) => c.id !== removed.id));
    setDeleteCard(null);
    showToast({
      message: L(locale, `Removed ${removed.brand} •••• ${removed.last4}`, `تمت إزالة ${removed.brand} •••• ${removed.last4}`),
      actionLabel: L(locale, "Undo", "تراجع"),
      onAction: () => setCards((prev) => [...prev, removed]),
    });
  };

  return (
    <PatientShell activePath="/patient/billing/invoices" title={L(locale, "Insurance & Payment Cards", "التأمين وبطاقات الدفع")}>
      <div className="grid gap-4 @min-[760px]:grid-cols-2">
        <M3Card
          variant="outlined"
          title={L(locale, "Active Health Insurance", "وثيقة التأمين الصحي النشطة")}
          aside={
            <M3Button
              variant="text"
              icon="edit"
              onClick={() => {
                setInsDraft(insurance);
                setEditInsOpen(true);
              }}
            >
              {L(locale, "Edit", "تعديل")}
            </M3Button>
          }
        >
          <div className="grid gap-2.5">
            <M3Row
              icon="verified_user"
              title={`${insurance.provider} · ${insurance.tier}`}
              detail={L(
                locale,
                `Policy #${insurance.policyNumber} · Co-pay ${insurance.copay}`,
                `وثيقة ${insurance.policyNumber} · التحمل ${insurance.copay}`,
              )}
              status={<M3StatusBadge status="Active" locale={locale} />}
            />
          </div>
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
            {cards.map((card) => (
              <M3Row
                key={card.id}
                icon="payments"
                title={`${card.brand} •••• ${card.last4}`}
                detail={L(locale, `Expires ${card.expiry}`, `تنتهي ${card.expiry}`)}
                status={
                  card.isDefault ? (
                    <M3Badge tone="primary">{L(locale, "Default", "افتراضية")}</M3Badge>
                  ) : undefined
                }
                menu={
                  <M3ActionMenu
                    ariaLabel={L(locale, `Card actions for ${card.brand}`, `إجراءات بطاقة ${card.brand}`)}
                    items={[
                      ...(!card.isDefault
                        ? [{ id: "default", label: L(locale, "Set as Default", "تعيين كافتراضية"), icon: "check_circle" as const, onClick: () => setDefaultCard(card.id) }]
                        : []),
                      { id: "remove", label: L(locale, "Remove Card", "حذف البطاقة"), icon: "delete", danger: true, onClick: () => setDeleteCard(card) },
                    ]}
                  />
                }
              />
            ))}
          </div>
        </M3Card>
      </div>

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
            label={L(locale, "Last 4 Digits", "آخر ٤ أرقام")}
            maxLength={4}
            placeholder="4242"
            value={cardLast4}
            onChange={(e) => setCardLast4(e.target.value.replace(/\D/g, "").slice(0, 4))}
          />
          <M3TextField
            label={L(locale, "Expiry (MM/YY)", "تاريخ الانتهاء")}
            placeholder="12/29"
            value={cardExpiry}
            onChange={(e) => setCardExpiry(e.target.value)}
          />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setAddCardOpen(false)}>
              {L(locale, "Cancel", "إلغاء")}
            </M3Button>
            <M3Button
              variant="filled"
              fullWidth
              disabled={cardLast4.length !== 4 || !cardExpiry.trim()}
              onClick={() => {
                setCards((prev) => [
                  ...prev,
                  { id: `c-${Date.now()}`, brand: cardBrand, last4: cardLast4, expiry: cardExpiry, isDefault: prev.length === 0 },
                ]);
                setCardLast4("");
                setAddCardOpen(false);
                showToast(L(locale, "Payment card added", "تمت إضافة البطاقة بنجاح"));
              }}
            >
              {L(locale, "Save Card", "حفظ البطاقة")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3BottomSheet
        open={editInsOpen}
        onClose={() => setEditInsOpen(false)}
        title={L(locale, "Update Health Insurance", "تحديث التأمين الصحي")}
      >
        <div className="grid gap-3">
          <M3TextField
            label={L(locale, "Insurance Provider", "شركة التأمين")}
            value={insDraft.provider}
            onChange={(e) => setInsDraft((d) => ({ ...d, provider: e.target.value }))}
          />
          <M3TextField
            label={L(locale, "Policy Number", "رقم الوثيقة")}
            value={insDraft.policyNumber}
            onChange={(e) => setInsDraft((d) => ({ ...d, policyNumber: e.target.value }))}
          />
          <M3TextField
            label={L(locale, "Network / Plan Tier", "فئة التغطية")}
            value={insDraft.tier}
            onChange={(e) => setInsDraft((d) => ({ ...d, tier: e.target.value }))}
          />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setEditInsOpen(false)}>
              {L(locale, "Cancel", "إلغاء")}
            </M3Button>
            <M3Button
              variant="filled"
              fullWidth
              disabled={!insDraft.provider.trim() || !insDraft.policyNumber.trim()}
              onClick={() => {
                setInsurance(insDraft);
                setEditInsOpen(false);
                showToast(L(locale, "Insurance details saved", "تم حفظ بيانات التأمين"));
              }}
            >
              {L(locale, "Save Policy", "حفظ الوثيقة")}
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
        confirmLabel={L(locale, "Remove", "حذف")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={confirmDeleteCard}
      >
        <p>
          {L(
            locale,
            `Remove ${deleteCard?.brand} •••• ${deleteCard?.last4} from your saved payment methods?`,
            `هل تريد إزالة ${deleteCard?.brand} •••• ${deleteCard?.last4} من وسائل الدفع المحفوظة؟`,
          )}
        </p>
      </M3Dialog>
    </PatientShell>
  );
}

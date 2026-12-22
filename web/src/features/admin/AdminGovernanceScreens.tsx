"use client";

import React, { useState } from "react";
import Link from "next/link";
import {
  M3ActionMenu,
  M3Badge,
  M3BarTrendChart,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3Chip,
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

interface DrugItem {
  id: string;
  name: string;
  code: string;
  drugClass: string;
  status: "Active" | "Voided";
}

export function AdminOverviewScreen() {
  const { locale } = useI18n();
  return (
    <M3AppShell title={L(locale, "Clinic Overview", "نظرة عامة")} activePath="/admin">
      <div className="grid gap-4">
        <M3StatsGrid
          items={[
            { label: L(locale, "Active Branches", "الفروع النشطة"), value: 3, detail: "Riyadh Main · North · Virtual", tone: "primary" },
            { label: L(locale, "Verified Doctors", "الأطباء المعتمدون"), value: 18, detail: L(locale, "2 pending license review", "٢ بانتظار المراجعة"), tone: "success" },
            { label: L(locale, "Today's Visits", "زيارات اليوم"), value: 94, detail: "96% on-time start" },
            { label: L(locale, "Emergency Access", "وصول الطوارئ"), value: 1, detail: L(locale, "Requires audit review", "يتطلب مراجعة"), tone: "warning" },
          ]}
        />

        <M3BarTrendChart
          title={L(locale, "Weekly Clinic Visits Trend", "اتجاه زيارات العيادة الأسبوعي")}
          subtitle={L(locale, "Last 7 days · All 3 branches", "آخر ٧ أيام · جميع الفروع")}
          points={[
            { label: "Sun", value: 82 },
            { label: "Mon", value: 96 },
            { label: "Tue", value: 88 },
            { label: "Wed", value: 104 },
            { label: "Thu", value: 91 },
            { label: "Fri", value: 64 },
            { label: "Sat", value: 94 },
          ]}
        />

        <div className="grid gap-4 @min-[820px]:grid-cols-2">
          <M3Card variant="outlined" title={L(locale, "Governance Shortcuts", "اختصارات الحوكمة")}>
            <div className="grid gap-2.5">
              <Link href="/admin/organization">
                <M3Row icon="apartment" title={L(locale, "Branches, Departments & Rooms", "الفروع والأقسام والغرف")} detail={L(locale, "Manage multi-clinic hierarchy", "إدارة هيكل العيادات")} />
              </Link>
              <Link href="/admin/doctor-verification">
                <M3Row icon="verified" title={L(locale, "Doctor License Verification", "اعتماد تراخيص الأطباء")} detail={L(locale, "Approve or reject medical credentials", "مراجعة اعتمادات الأطباء")} />
              </Link>
              <Link href="/admin/staff">
                <M3Row icon="group" title={L(locale, "Staff & Role Assignments", "الموظفون والصلاحيات")} detail={L(locale, "Staff accounts & clinic permissions", "حسابات الموظفين والصلاحيات")} />
              </Link>
            </div>
          </M3Card>

          <M3Card variant="outlined" title={L(locale, "Compliance & Safety", "الامتثال والسلامة")}>
            <div className="grid gap-2.5">
              <Link href="/admin/audit-logs">
                <M3Row icon="shield" title={L(locale, "Security & Audit Log", "سجل التدقيق والأمان")} detail={L(locale, "Patient record access & security events", "سجل الوصول للبيانات الصحية والأمان")} />
              </Link>
              <Link href="/admin/break-glass">
                <M3Row icon="warning" title={L(locale, "Emergency Access Review", "مراجعة الوصول الطارئ")} detail={L(locale, "1 event awaiting compliance sign-off", "حدث واحد بانتظار المراجعة")} status={<M3Badge tone="warning">1</M3Badge>} />
              </Link>
              <Link href="/admin/settings">
                <M3Row icon="settings" title={L(locale, "Clinic Policies & Hours", "سياسات العيادة والإعدادات")} detail={L(locale, "Cancellation rules, tax, and booking holds", "قواعد الإلغاء والضريبة ومدة الحجز")} />
              </Link>
            </div>
          </M3Card>
        </div>
      </div>
    </M3AppShell>
  );
}

export function AdminCatalogScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [query, setQuery] = useState("");
  const [catalog, setCatalog] = useState<DrugItem[]>([
    { id: "d1", name: "Atorvastatin 20 mg", code: "SFDA-10482", drugClass: "Statin", status: "Active" },
    { id: "d2", name: "Amlodipine 5 mg", code: "SFDA-20911", drugClass: "Calcium Channel Blocker", status: "Active" },
    { id: "d3", name: "Amoxicillin 500 mg", code: "SFDA-33104", drugClass: "Penicillin Antibiotic", status: "Active" },
  ]);
  const [sheetOpen, setSheetOpen] = useState(false);
  const [editing, setEditing] = useState<DrugItem | null>(null);
  const [name, setName] = useState("");
  const [code, setCode] = useState("");
  const [drugClass, setDrugClass] = useState("");
  const [archiveTarget, setArchiveTarget] = useState<DrugItem | null>(null);

  const visible = catalog.filter(
    (d) =>
      !query.trim() ||
      `${d.name} ${d.code} ${d.drugClass}`.toLowerCase().includes(query.trim().toLowerCase()),
  );

  const openCreate = () => {
    setEditing(null);
    setName("");
    setCode("SFDA-");
    setDrugClass("");
    setSheetOpen(true);
  };

  const openEdit = (d: DrugItem) => {
    setEditing(d);
    setName(d.name);
    setCode(d.code);
    setDrugClass(d.drugClass);
    setSheetOpen(true);
  };

  const saveDrug = () => {
    if (!name.trim() || !code.trim()) return;
    if (editing) {
      setCatalog((prev) =>
        prev.map((x) => (x.id === editing.id ? { ...x, name: name.trim(), code: code.trim(), drugClass: drugClass.trim() || x.drugClass } : x)),
      );
      showToast(L(locale, "Medication updated in catalog", "تم تحديث الدواء في الدليل"));
    } else {
      setCatalog((prev) => [
        { id: `d-${Date.now()}`, name: name.trim(), code: code.trim(), drugClass: drugClass.trim() || "General", status: "Active" },
        ...prev,
      ]);
      showToast(L(locale, "Medication added to catalog", "تمت إضافة الدواء للدليل"));
    }
    setSheetOpen(false);
  };

  return (
    <M3AppShell title={L(locale, "Drug Catalog", "دليل الأدوية")} activePath="/admin/catalog">
      <div className="grid gap-4">
        <div className="flex min-w-0 flex-wrap items-end justify-between gap-3">
          <div className="min-w-0 flex-1 basis-full @min-[520px]:basis-[220px]">
            <M3TextField label={L(locale, "Search Medication Catalog", "بحث في دليل الأدوية")} leadingIcon="search" value={query} onChange={(e) => setQuery(e.target.value)} />
          </div>
          <M3Button variant="filled" icon="add" onClick={openCreate}>
            {L(locale, "Add Medication", "إضافة دواء")}
          </M3Button>
        </div>

        <M3ResponsiveTable
          ariaLabel={L(locale, "Drug catalog", "دليل الأدوية")}
          columns={[L(locale, "Medication", "الدواء"), "SFDA Code", L(locale, "Class", "التصنيف"), L(locale, "Status", "الحالة"), L(locale, "Actions", "إجراءات")]}
          rows={visible.map((d) => ({
            id: d.id,
            cells: [
              d.name,
              d.code,
              d.drugClass,
              <M3StatusBadge key={`st-${d.id}`} status={d.status} locale={locale} />,
              <M3ActionMenu
                key={`act-${d.id}`}
                ariaLabel={L(locale, `Actions for ${d.name}`, `إجراءات ${d.name}`)}
                items={[
                  { id: "edit", label: L(locale, "Edit Medication", "تعديل الدواء"), icon: "edit", onClick: () => openEdit(d) },
                  ...(d.status === "Active"
                    ? [{ id: "archive", label: L(locale, "Archive Medication", "أرشفة الدواء"), icon: "delete" as const, danger: true, onClick: () => setArchiveTarget(d) }]
                    : [{
                        id: "restore",
                        label: L(locale, "Restore Medication", "استعادة الدواء"),
                        icon: "check_circle" as const,
                        onClick: () => {
                          setCatalog((prev) => prev.map((x) => (x.id === d.id ? { ...x, status: "Active" } : x)));
                          showToast(L(locale, `Reactivated ${d.name}`, `تم إعادة تفعيل ${d.name}`));
                        },
                      }]),
                ]}
              />,
            ],
          }))}
        />
      </div>

      <M3BottomSheet
        open={sheetOpen}
        onClose={() => setSheetOpen(false)}
        title={editing ? L(locale, "Edit Medication", "تعديل الدواء") : L(locale, "Add Medication to Formulary", "إضافة دواء جديد")}
      >
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Medication & Strength", "اسم الدواء والتركيز")} value={name} onChange={(e) => setName(e.target.value)} />
          <M3TextField label="SFDA Code" value={code} onChange={(e) => setCode(e.target.value)} />
          <M3TextField label={L(locale, "Therapeutic Class", "التصنيف العلاجي")} value={drugClass} onChange={(e) => setDrugClass(e.target.value)} />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setSheetOpen(false)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button variant="filled" fullWidth disabled={!name.trim() || !code.trim()} onClick={saveDrug}>
              {L(locale, "Save Medication", "حفظ")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3Dialog
        open={archiveTarget !== null}
        onClose={() => setArchiveTarget(null)}
        icon="warning"
        destructive
        title={L(locale, "Archive Medication?", "أرشفة الدواء؟")}
        confirmLabel={L(locale, "Archive", "أرشفة")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => {
          if (!archiveTarget) return;
          const item = archiveTarget;
          setCatalog((prev) => prev.map((x) => (x.id === item.id ? { ...x, status: "Voided" } : x)));
          setArchiveTarget(null);
          showToast({
            message: L(locale, `Archived ${item.name}`, `تمت أرشفة ${item.name}`),
            actionLabel: L(locale, "Undo", "تراجع"),
            onAction: () => setCatalog((prev) => prev.map((x) => (x.id === item.id ? { ...x, status: "Active" } : x))),
          });
        }}
      >
        <p>{L(locale, `Archiving "${archiveTarget?.name}" prevents clinicians from selecting it on new prescriptions.`, `أرشفة "${archiveTarget?.name}" تمنع اختياره في الوصفات الجديدة مع الحفاظ على السجل السابق.`)}</p>
      </M3Dialog>
    </M3AppShell>
  );
}

export function AdminAuditLogsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [query, setQuery] = useState("");
  const [outcome, setOutcome] = useState<"all" | "Completed" | "Pending">("all");
  const allRows = [
    { id: "a1", time: "14:12:04", actor: "Dr. Omar Hassan", action: "Viewed Patient Chart", outcome: "Completed" as const },
    { id: "a2", time: "13:55:18", actor: "Dr. Omar Hassan", action: "Emergency Chart Access Granted", outcome: "Pending" as const },
    { id: "a3", time: "12:40:09", actor: "Khalid Al-Saud (Admin)", action: "Approved Doctor License", outcome: "Completed" as const },
  ];
  const visible = allRows.filter(
    (r) =>
      (outcome === "all" || r.outcome === outcome) &&
      (!query.trim() || `${r.actor} ${r.action}`.toLowerCase().includes(query.trim().toLowerCase())),
  );

  const exportCsv = () => {
    const csv = ["Time,Actor,Action,Outcome", ...visible.map((r) => `${r.time},"${r.actor}","${r.action}",${r.outcome}`)].join("\n");
    const url = URL.createObjectURL(new Blob([csv], { type: "text/csv;charset=utf-8;" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = "al-shifa-audit-log.csv";
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    showToast(L(locale, `Exported ${visible.length} audit entries`, `تم تصدير ${visible.length} سجل تدقيق`));
  };

  return (
    <M3AppShell title={L(locale, "Audit Log", "سجل التدقيق")} activePath="/admin/audit-logs">
      <div className="grid gap-4">
        <div className="flex min-w-0 flex-wrap items-end justify-between gap-3">
          <div className="min-w-0 flex-1 basis-full @min-[520px]:basis-[220px]">
            <M3TextField label={L(locale, "Filter by User or Action", "بحث حسب المستخدم أو الإجراء")} leadingIcon="search" value={query} onChange={(e) => setQuery(e.target.value)} />
          </div>
          <M3Button variant="tonal" icon="download" onClick={exportCsv}>
            {L(locale, "Export CSV", "تصدير CSV")}
          </M3Button>
        </div>
        <div className="flex flex-wrap gap-2">
          {(["all", "Completed", "Pending"] as const).map((f) => (
            <M3Chip key={f} variant="filter" selected={outcome === f} onClick={() => setOutcome(f)}>
              {f === "all" ? L(locale, "All Events", "الكل") : f}
            </M3Chip>
          ))}
        </div>
        <M3ResponsiveTable
          ariaLabel={L(locale, "Audit log", "سجل التدقيق")}
          columns={[L(locale, "Timestamp", "الوقت"), L(locale, "Actor", "المستخدم"), L(locale, "Action", "الإجراء"), L(locale, "Outcome", "النتيجة")]}
          rows={visible.map((r) => ({
            id: r.id,
            cells: [r.time, r.actor, r.action, <M3StatusBadge key={r.id} status={r.outcome} locale={locale} />],
          }))}
        />
      </div>
    </M3AppShell>
  );
}

export function AdminBreakGlassReviewScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [status, setStatus] = useState<"Pending" | "Completed" | "Failed">("Pending");
  const [flagOpen, setFlagOpen] = useState(false);

  return (
    <M3AppShell title={L(locale, "Emergency Access", "الوصول الطارئ")} activePath="/admin/break-glass">
      <div className="grid gap-4">
        <M3SafetyBanner
          variant="warning"
          title={L(locale, "Health Data Emergency Access Oversight", "رقابة الوصول الطارئ للبيانات الصحية")}
          description={L(locale, "Every emergency access grant expires automatically in 60 minutes and requires Compliance Officer sign-off.", "تنتهي صلاحية الوصول الطارئ تلقائيًا خلال ٦٠ دقيقة وتتطلب مراجعة مسؤول الامتثال.")}
        />
        <M3Row
          icon="warning"
          title="Dr. Omar Hassan → Patient #P-9042"
          detail={L(locale, "Acute Chest Pain Emergency · Granted 13:55 · Justification: Emergency triage consult", "ألم صدر طارئ · مُنح ١٣:٥٥ · المبرر: استشارة فرز طارئة")}
          status={<M3StatusBadge status={status} locale={locale} />}
          actions={
            status === "Pending" ? (
              <>
                <M3Button variant="outlined" icon="warning" onClick={() => setFlagOpen(true)}>
                  {L(locale, "Flag Review", "طلب تحقيق")}
                </M3Button>
                <M3Button
                  variant="filled"
                  icon="verified"
                  onClick={() => {
                    setStatus("Completed");
                    showToast(L(locale, "Emergency access audit approved", "تم اعتماد مراجعة الوصول الطارئ"));
                  }}
                >
                  {L(locale, "Approve Audit", "اعتماد المراجعة")}
                </M3Button>
              </>
            ) : undefined
          }
        />
      </div>

      <M3Dialog
        open={flagOpen}
        onClose={() => setFlagOpen(false)}
        icon="warning"
        destructive
        title={L(locale, "Flag for Compliance Investigation?", "تحويل الحدث للتحقيق؟")}
        confirmLabel={L(locale, "Flag Event", "تأكيد التحويل")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => {
          setStatus("Failed");
          setFlagOpen(false);
          showToast(L(locale, "Event flagged for compliance officer review", "تم تحويل الحدث لمسؤول الامتثال"));
        }}
      >
        <p>{L(locale, "Flagging this emergency access grant notifies the Clinic Compliance Officer for formal review.", "سيؤدي تحويل هذا الحدث إلى إشعار مسؤول الامتثال لإجراء مراجعة رسمية.")}</p>
      </M3Dialog>
    </M3AppShell>
  );
}

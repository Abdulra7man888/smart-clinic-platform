"use client";

import React, { useState } from "react";
import {
  M3ActionMenu,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3Dialog,
  M3ResponsiveTable,
  M3Row,
  M3SafetyBanner,
  M3Select,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

interface PrescriptionRow {
  id: string;
  patient: string;
  drug: string;
  dosage: string;
  refills: number;
  status: "Active" | "Revoked";
}

interface LabOrderItem {
  id: string;
  patient: string;
  test: string;
  priority: "Routine" | "Urgent";
  note: string;
  status: "Pending" | "Completed";
}

export function DoctorPrescriptionsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [drug, setDrug] = useState("Atorvastatin 20 mg");
  const [dosage, setDosage] = useState("1 tablet nightly · 30 days");
  const [refills, setRefills] = useState("2");
  const [list, setList] = useState<PrescriptionRow[]>([
    { id: "RX-2026-9941", patient: "Sara Al-Mansour", drug: "Atorvastatin 20 mg", dosage: "1 tablet nightly · 30 days", refills: 2, status: "Active" },
  ]);
  const [editing, setEditing] = useState<PrescriptionRow | null>(null);
  const [revokeTarget, setRevokeTarget] = useState<PrescriptionRow | null>(null);

  const penicillinConflict = /penicillin|amoxicillin/i.test(drug);

  const submitRx = () => {
    if (!drug.trim() || penicillinConflict) return;
    if (editing) {
      setList((prev) =>
        prev.map((x) =>
          x.id === editing.id
            ? { ...x, drug: drug.trim(), dosage: dosage.trim(), refills: Number(refills) || 0 }
            : x,
        ),
      );
      setEditing(null);
      showToast(L(locale, "Prescription updated", "تم تحديث الوصفة الطبية"));
    } else {
      const code = `RX-2026-${Math.floor(1000 + Math.random() * 9000)}`;
      setList((prev) => [
        { id: code, patient: "Sara Al-Mansour", drug: drug.trim(), dosage: dosage.trim(), refills: Number(refills) || 0, status: "Active" },
        ...prev,
      ]);
      showToast(L(locale, `Signed prescription ${code}`, `تم توقيع الوصفة ${code}`));
    }
  };

  return (
    <M3AppShell title={L(locale, "Write & Manage Prescriptions", "الوصفات الطبية")} activePath="/doctor/prescriptions">
      <div className="grid gap-4">
        <M3SafetyBanner
          variant="critical"
          title={L(locale, "Active Allergy Alert: Penicillin", "تنبيه حساسية نشط: البنسلين")}
          description={L(
            locale,
            "Patient Sara Al-Mansour has a documented severe Penicillin allergy. Prescribing contraindicated agents is blocked.",
            "لدى المريضة سارة المنصور حساسية شديدة موثقة من البنسلين.",
          )}
        />

        <div className="grid gap-4 @min-[820px]:grid-cols-[minmax(0,1fr)_minmax(0,1.5fr)]">
          <M3Card
            variant="outlined"
            title={
              editing
                ? L(locale, `Edit Prescription ${editing.id}`, `تعديل الوصفة ${editing.id}`)
                : L(locale, "New Electronic Prescription", "وصفة إلكترونية جديدة")
            }
          >
            <div className="grid gap-3">
              <M3TextField
                label={L(locale, "Medication", "الدواء")}
                value={drug}
                onChange={(e) => setDrug(e.target.value)}
                errorText={penicillinConflict ? L(locale, "Blocked: Patient is severely allergic to Penicillin!", "ممنوع: المريضة لديها حساسية شديدة من البنسلين!") : undefined}
              />
              <M3TextField label={L(locale, "Dosage & Duration", "الجرعة والمدة")} value={dosage} onChange={(e) => setDosage(e.target.value)} />
              <M3TextField label={L(locale, "Refills Allowed", "عدد مرات إعادة الصرف")} type="number" min={0} max={6} value={refills} onChange={(e) => setRefills(e.target.value)} />
              <div className="flex flex-wrap gap-2">
                <M3Button variant="filled" icon="qr_code" disabled={!drug.trim() || penicillinConflict} onClick={submitRx}>
                  {editing ? L(locale, "Save Changes", "حفظ التعديلات") : L(locale, "Sign & Generate Code", "توقيع وإصدار الرمز")}
                </M3Button>
                {editing && (
                  <M3Button variant="outlined" onClick={() => setEditing(null)}>
                    {L(locale, "Cancel Edit", "إلغاء")}
                  </M3Button>
                )}
              </div>
            </div>
          </M3Card>

          <M3ResponsiveTable
            ariaLabel={L(locale, "Issued prescriptions", "الوصفات الصادرة")}
            columns={[L(locale, "Code", "الرمز"), L(locale, "Medication", "الدواء"), L(locale, "Status", "الحالة"), L(locale, "Actions", "إجراءات")]}
            rows={list.map((rx) => ({
              id: rx.id,
              cells: [
                rx.id,
                `${rx.drug} · ${rx.dosage} (${rx.refills} refills)`,
                <M3StatusBadge key={`st-${rx.id}`} status={rx.status} locale={locale} />,
                rx.status === "Active" ? (
                  <M3ActionMenu
                    key={`act-${rx.id}`}
                    ariaLabel={L(locale, `Actions for ${rx.id}`, `إجراءات ${rx.id}`)}
                    items={[
                      {
                        id: "edit",
                        label: L(locale, "Edit Prescription", "تعديل الوصفة"),
                        icon: "edit",
                        onClick: () => {
                          setEditing(rx);
                          setDrug(rx.drug);
                          setDosage(rx.dosage);
                          setRefills(String(rx.refills));
                        },
                      },
                      {
                        id: "revoke",
                        label: L(locale, "Revoke Prescription", "إلغاء الوصفة"),
                        icon: "delete",
                        danger: true,
                        onClick: () => setRevokeTarget(rx),
                      },
                    ]}
                  />
                ) : (
                  "—"
                ),
              ],
            }))}
          />
        </div>
      </div>

      <M3Dialog
        open={revokeTarget !== null}
        onClose={() => setRevokeTarget(null)}
        icon="warning"
        destructive
        title={L(locale, "Revoke Prescription?", "إلغاء الوصفة الطبية؟")}
        confirmLabel={L(locale, "Revoke Prescription", "تأكيد الإلغاء")}
        cancelLabel={L(locale, "Keep Active", "إبقاء نشطة")}
        onConfirm={() => {
          if (!revokeTarget) return;
          const id = revokeTarget.id;
          setList((prev) => prev.map((x) => (x.id === id ? { ...x, status: "Revoked" } : x)));
          setRevokeTarget(null);
          showToast(L(locale, `Revoked prescription ${id} — pharmacy code invalidated`, `تم إلغاء الوصفة ${id} وإبطال رمز الصيدلية`));
        }}
      >
        <p>
          {L(
            locale,
            `Revoking ${revokeTarget?.id} (${revokeTarget?.drug}) immediately invalidates its pharmacy verification code so it cannot be dispensed.`,
            `سيؤدي إلغاء ${revokeTarget?.id} (${revokeTarget?.drug}) إلى إبطال رمز التحقق فورًا لمنع صرفها.`,
          )}
        </p>
      </M3Dialog>
    </M3AppShell>
  );
}

export function DoctorLabsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [labs, setLabs] = useState<LabOrderItem[]>([
    { id: "lab-1", patient: "Sara Al-Mansour", test: "Lipid Panel (LDL 92 mg/dL)", priority: "Routine", note: "Awaiting clinician review and patient release", status: "Pending" },
    { id: "lab-2", patient: "Faisal Al-Qahtani", test: "Average Blood Sugar · HbA1c (6.4%)", priority: "Urgent", note: "Slightly elevated — discuss lifestyle plan", status: "Pending" },
  ]);
  const [orderOpen, setOrderOpen] = useState(false);
  const [newPatient, setNewPatient] = useState("Sara Al-Mansour");
  const [newTest, setNewTest] = useState("Complete Blood Count (CBC)");
  const [newPriority, setNewPriority] = useState<LabOrderItem["priority"]>("Routine");
  const [newNote, setNewNote] = useState("");
  const [commentTarget, setCommentTarget] = useState<LabOrderItem | null>(null);
  const [commentDraft, setCommentDraft] = useState("");

  return (
    <M3AppShell title={L(locale, "Lab & Imaging Reviews", "نتائج التحاليل")} activePath="/doctor/labs">
      <div className="grid gap-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <p className="text-body-md text-on-surface-variant">
            {L(locale, "Review incoming test results, add patient commentary, or order a new test.", "راجع نتائج التحاليل وأضف ملاحظاتك أو اطلب تحليلًا جديدًا.")}
          </p>
          <M3Button variant="filled" icon="add" onClick={() => setOrderOpen(true)}>
            {L(locale, "Order New Lab", "طلب تحليل جديد")}
          </M3Button>
        </div>

        <div className="grid gap-3">
          {labs.map((lab) => (
            <M3Row
              key={lab.id}
              icon="science"
              title={`${lab.patient} · ${lab.test}`}
              detail={`${lab.priority} · ${lab.note}`}
              status={<M3StatusBadge status={lab.status} locale={locale} />}
              menu={
                <M3ActionMenu
                  ariaLabel={L(locale, `Actions for ${lab.test}`, `إجراءات ${lab.test}`)}
                  items={[
                    {
                      id: "note",
                      label: L(locale, "Edit Clinician Note", "تعديل ملاحظة الطبيب"),
                      icon: "edit",
                      onClick: () => {
                        setCommentTarget(lab);
                        setCommentDraft(lab.note);
                      },
                    },
                  ]}
                />
              }
              actions={
                lab.status === "Pending" ? (
                  <M3Button
                    variant="filled"
                    icon="verified"
                    onClick={() => {
                      setLabs((prev) => prev.map((l) => (l.id === lab.id ? { ...l, status: "Completed" } : l)));
                      showToast(L(locale, `Released ${lab.test} to ${lab.patient}`, `تم اعتماد وإصدار ${lab.test} للمريض`));
                    }}
                  >
                    {L(locale, "Sign & Release", "اعتماد وإصدار")}
                  </M3Button>
                ) : undefined
              }
            />
          ))}
        </div>
      </div>

      <M3BottomSheet
        open={orderOpen}
        onClose={() => setOrderOpen(false)}
        title={L(locale, "Order New Lab Test", "طلب تحليل مخبري جديد")}
      >
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Patient Name", "اسم المريض")} value={newPatient} onChange={(e) => setNewPatient(e.target.value)} />
          <M3TextField label={L(locale, "Test / Panel", "اسم التحليل")} value={newTest} onChange={(e) => setNewTest(e.target.value)} />
          <M3Select label={L(locale, "Priority", "الأولوية")} value={newPriority} onChange={(e) => setNewPriority(e.target.value as LabOrderItem["priority"])}>
            <option value="Routine">{L(locale, "Routine", "اعتيادي")}</option>
            <option value="Urgent">{L(locale, "Urgent", "عاجل")}</option>
          </M3Select>
          <M3TextField label={L(locale, "Clinical Indication", "المبرر الطبي")} value={newNote} onChange={(e) => setNewNote(e.target.value)} placeholder={L(locale, "e.g. Annual fasting check", "مثال: فحص دوري صائم")} />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setOrderOpen(false)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button
              variant="filled"
              fullWidth
              disabled={!newPatient.trim() || !newTest.trim()}
              onClick={() => {
                setLabs((prev) => [
                  {
                    id: `lab-${Date.now()}`,
                    patient: newPatient.trim(),
                    test: newTest.trim(),
                    priority: newPriority,
                    note: newNote.trim() || L(locale, "Ordered by clinician", "طلب جديد من الطبيب"),
                    status: "Pending",
                  },
                  ...prev,
                ]);
                setNewNote("");
                setOrderOpen(false);
                showToast(L(locale, "Lab order sent to central lab", "تم إرسال طلب التحليل للمختبر"));
              }}
            >
              {L(locale, "Submit Order", "إرسال الطلب")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3BottomSheet
        open={commentTarget !== null}
        onClose={() => setCommentTarget(null)}
        title={L(locale, "Clinician Lab Commentary", "ملاحظة الطبيب على التحليل")}
      >
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Patient-Friendly Note", "ملاحظة واضحة للمريض")} value={commentDraft} onChange={(e) => setCommentDraft(e.target.value)} />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setCommentTarget(null)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button
              variant="filled"
              fullWidth
              onClick={() => {
                if (!commentTarget) return;
                setLabs((prev) => prev.map((l) => (l.id === commentTarget.id ? { ...l, note: commentDraft.trim() || l.note } : l)));
                setCommentTarget(null);
                showToast(L(locale, "Lab commentary saved", "تم حفظ ملاحظة التحليل"));
              }}
            >
              {L(locale, "Save Note", "حفظ")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>
    </M3AppShell>
  );
}

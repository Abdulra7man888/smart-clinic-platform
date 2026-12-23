"use client";

import React, { useState } from "react";
import {
  M3ActionMenu,
  M3BottomSheet,
  M3Button,
  M3Row,
  M3Select,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

export { DoctorPrescriptionsScreen } from "./DoctorPrescriptionsScreen";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

interface LabOrderItem {
  id: string;
  patient: string;
  test: string;
  priority: "Routine" | "Urgent";
  note: string;
  status: "Pending" | "Completed";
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

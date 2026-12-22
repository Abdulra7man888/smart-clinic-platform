"use client";

import React, { useState } from "react";
import Link from "next/link";
import {
  M3ActionMenu,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3ChatThread,
  M3Dialog,
  M3Row,
  M3SafetyBanner,
  M3Select,
  M3StatusBadge,
  M3TextField,
  type M3ChatMessage,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
export {
  DoctorFollowUpInboxScreen,
  DoctorPayoutsScreen,
} from "./DoctorInboxPayoutsScreens";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

export function DoctorCarePlansScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [goals, setGoals] = useState([
    { id: "g1", title: "Target LDL Cholesterol below 100 mg/dL", cadence: "Repeat lab in 12 weeks" },
    { id: "g2", title: "Home blood pressure log 3x/week", cadence: "Target below 125/80" },
  ]);
  const [referrals, setReferrals] = useState([
    { id: "r1", specialty: "Dietetics & Nutrition", reason: "Cardiovascular lifestyle consult", status: "Active" as const },
  ]);
  const [newGoal, setNewGoal] = useState("");
  const [newCadence, setNewCadence] = useState("");
  const [editingGoalId, setEditingGoalId] = useState<string | null>(null);
  const [refSpec, setRefSpec] = useState("");
  const [refReason, setRefReason] = useState("");

  const saveGoal = () => {
    if (!newGoal.trim()) return;
    if (editingGoalId) {
      setGoals((prev) =>
        prev.map((g) => (g.id === editingGoalId ? { ...g, title: newGoal.trim(), cadence: newCadence.trim() || g.cadence } : g)),
      );
      setEditingGoalId(null);
      showToast(L(locale, "Care plan goal updated", "تم تحديث هدف خطة الرعاية"));
    } else {
      setGoals((prev) => [...prev, { id: `g-${Date.now()}`, title: newGoal.trim(), cadence: newCadence.trim() || "Ongoing" }]);
      showToast(L(locale, "Goal added to care plan", "تمت إضافة الهدف إلى خطة الرعاية"));
    }
    setNewGoal("");
    setNewCadence("");
  };

  return (
    <M3AppShell title={L(locale, "Care Plan & Referrals", "خطط الرعاية والإحالات")} activePath="/doctor/patients">
      <div className="grid gap-4 @min-[820px]:grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)]">
        <M3Card variant="outlined" title={L(locale, "Patient Care Plan Goals", "أهداف خطة الرعاية")}>
          <div className="grid gap-3">
            {goals.map((g) => (
              <M3Row
                key={g.id}
                icon="check_circle"
                title={g.title}
                detail={g.cadence}
                menu={
                  <M3ActionMenu
                    ariaLabel={L(locale, `Actions for goal`, `إجراءات الهدف`)}
                    items={[
                      {
                        id: "edit",
                        label: L(locale, "Edit Goal", "تعديل الهدف"),
                        icon: "edit",
                        onClick: () => {
                          setEditingGoalId(g.id);
                          setNewGoal(g.title);
                          setNewCadence(g.cadence);
                        },
                      },
                      {
                        id: "remove",
                        label: L(locale, "Remove Goal", "حذف الهدف"),
                        icon: "delete",
                        danger: true,
                        onClick: () => {
                          setGoals((prev) => prev.filter((x) => x.id !== g.id));
                          showToast({
                            message: L(locale, "Goal removed", "تم حذف الهدف"),
                            actionLabel: L(locale, "Undo", "تراجع"),
                            onAction: () => setGoals((prev) => [...prev, g]),
                          });
                        },
                      },
                    ]}
                  />
                }
              />
            ))}
            <div className="grid gap-2.5 border-t border-outline-variant pt-3">
              <M3TextField
                label={editingGoalId ? L(locale, "Edit Goal", "تعديل الهدف") : L(locale, "Add New Goal", "إضافة هدف جديد")}
                value={newGoal}
                onChange={(e) => setNewGoal(e.target.value)}
                placeholder={L(locale, "e.g. 30-minute walk 5 days/week", "مثال: المشي ٣٠ دقيقة ٥ أيام أسبوعيًا")}
              />
              <M3TextField
                label={L(locale, "Schedule / Target", "التكرار أو الهدف")}
                value={newCadence}
                onChange={(e) => setNewCadence(e.target.value)}
                placeholder={L(locale, "e.g. Daily · 12 weeks", "مثال: يوميًا · ١٢ أسبوعًا")}
              />
              <div className="flex gap-2">
                <M3Button variant="filled" icon="add" disabled={!newGoal.trim()} onClick={saveGoal}>
                  {editingGoalId ? L(locale, "Update Goal", "تحديث الهدف") : L(locale, "Add Goal", "إضافة هدف")}
                </M3Button>
                {editingGoalId && (
                  <M3Button variant="outlined" onClick={() => { setEditingGoalId(null); setNewGoal(""); setNewCadence(""); }}>
                    {L(locale, "Cancel", "إلغاء")}
                  </M3Button>
                )}
              </div>
            </div>
          </div>
        </M3Card>

        <M3Card variant="outlined" title={L(locale, "Specialist Referrals", "الإحالات التخصصية")}>
          <div className="grid gap-3">
            {referrals.map((r) => (
              <M3Row
                key={r.id}
                icon="stethoscope"
                title={r.specialty}
                detail={r.reason}
                status={<M3StatusBadge status={r.status} locale={locale} />}
                menu={
                  <M3ActionMenu
                    ariaLabel={L(locale, `Actions for ${r.specialty}`, `إجراءات ${r.specialty}`)}
                    items={[
                      {
                        id: "cancel",
                        label: L(locale, "Cancel Referral", "إلغاء الإحالة"),
                        icon: "delete",
                        danger: true,
                        onClick: () => {
                          setReferrals((prev) => prev.filter((x) => x.id !== r.id));
                          showToast({
                            message: L(locale, `Cancelled referral to ${r.specialty}`, `تم إلغاء الإحالة إلى ${r.specialty}`),
                            actionLabel: L(locale, "Undo", "تراجع"),
                            onAction: () => setReferrals((prev) => [...prev, r]),
                          });
                        },
                      },
                    ]}
                  />
                }
              />
            ))}
            <div className="grid gap-2.5 border-t border-outline-variant pt-3">
              <M3TextField label={L(locale, "Specialty", "التخصص")} value={refSpec} onChange={(e) => setRefSpec(e.target.value)} placeholder={L(locale, "e.g. Endocrinology", "مثال: الغدد الصماء")} />
              <M3TextField label={L(locale, "Reason", "سبب الإحالة")} value={refReason} onChange={(e) => setRefReason(e.target.value)} />
              <M3Button
                variant="tonal"
                icon="add"
                disabled={!refSpec.trim()}
                onClick={() => {
                  setReferrals((prev) => [...prev, { id: `r-${Date.now()}`, specialty: refSpec.trim(), reason: refReason.trim() || "Specialist evaluation", status: "Active" }]);
                  setRefSpec("");
                  setRefReason("");
                  showToast(L(locale, "Specialist referral created", "تم إنشاء الإحالة التخصصية"));
                }}
              >
                {L(locale, "Create Referral", "إنشاء إحالة")}
              </M3Button>
            </div>
          </div>
        </M3Card>
      </div>
    </M3AppShell>
  );
}

export function DoctorAsyncVisitsScreen() {
  const { locale } = useI18n();
  const [messages, setMessages] = useState<M3ChatMessage[]>([
    {
      id: "m1",
      sender: "Sara Al-Mansour",
      body: "Morning blood pressure readings: 118/76, 121/78, 119/75 mmHg. No dizziness or side effects.",
      time: "09:42 AM",
      outgoing: false,
    },
  ]);

  const handleSend = (text: string) => {
    setMessages((prev) => [
      ...prev,
      {
        id: `m-${Date.now()}`,
        sender: L(locale, "You (Clinician)", "أنت (الطبيب)"),
        body: text,
        time: L(locale, "Just now", "الآن"),
        outgoing: true,
      },
    ]);
  };

  const hasReply = messages.some((m) => m.outgoing);

  return (
    <M3AppShell title={L(locale, "Message Consultations", "الاستشارات الكتابية")} activePath="/doctor/follow-up">
      <div className="grid gap-4 @min-[860px]:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
        <M3Card
          variant="outlined"
          title="Sara Al-Mansour · Home Blood Pressure Log"
          aside={<M3StatusBadge status={hasReply ? "Completed" : "Waiting"} locale={locale} />}
        >
          <M3ChatThread
            messages={messages}
            onSend={handleSend}
            placeholder={L(locale, "Write clinical guidance…", "اكتب التوجيه الطبي…")}
            sendLabel={L(locale, "Send clinical reply", "إرسال الرد الطبي")}
            quickReplies={
              locale === "ar"
                ? ["القراءات ممتازة، استمري على الجرعة الحالية", "يرجى حجز متابعة خلال ٤ أسابيع"]
                : ["Readings look great — continue current dose", "Please book a follow-up in 4 weeks"]
            }
          />
        </M3Card>

        <M3Card variant="outlined" title={L(locale, "Patient Context", "ملخص المريض")}>
          <div className="grid gap-2.5">
            <M3SafetyBanner
              variant="critical"
              title={L(locale, "Allergy: Penicillin", "حساسية: البنسلين")}
              description={L(locale, "Severe · Active", "شديدة · نشطة")}
            />
            <M3Row icon="medication" title="Atorvastatin 20 mg" detail={L(locale, "1 tablet nightly · Active", "قرص واحد مساءً · نشط")} />
          </div>
        </M3Card>
      </div>
    </M3AppShell>
  );
}

export function DoctorPatientChartScreen({ patientId }: { patientId: string }) {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [allergies, setAllergies] = useState([
    { id: "al1", substance: "Penicillin", severity: "Severe", reaction: "Anaphylaxis / Rash" },
  ]);
  const [conditions, setConditions] = useState([
    { id: "c1", name: "Essential Hypertension", status: "Active" as "Active" | "Completed" },
    { id: "c2", name: "Hyperlipidemia", status: "Active" as "Active" | "Completed" },
  ]);
  const [sheetOpen, setSheetOpen] = useState<"allergy" | "condition" | null>(null);
  const [substance, setSubstance] = useState("");
  const [severity, setSeverity] = useState("Severe");
  const [reaction, setReaction] = useState("");
  const [conditionName, setConditionName] = useState("");
  const [removeAllergy, setRemoveAllergy] = useState<{ id: string; substance: string } | null>(null);

  return (
    <M3AppShell title={L(locale, "Patient Chart", "ملف المريض السريري")} activePath="/doctor/patients">
      <div className="grid gap-4">
        {allergies.length > 0 && (
          <M3SafetyBanner
            variant="critical"
            title={`${L(locale, "Allergies", "الحساسية")}: ${allergies.map((a) => `${a.substance} (${a.severity})`).join(", ")}`}
            description={`Patient ID: ${patientId} · Blood Type: O+`}
          />
        )}

        <div className="grid gap-4 @min-[820px]:grid-cols-2">
          <M3Card
            variant="outlined"
            title={L(locale, "Documented Allergies", "الحساسية الموثقة")}
            aside={
              <M3Button variant="tonal" icon="add" onClick={() => setSheetOpen("allergy")}>
                {L(locale, "Add Allergy", "إضافة حساسية")}
              </M3Button>
            }
          >
            <div className="grid gap-2.5">
              {allergies.map((al) => (
                <M3Row
                  key={al.id}
                  icon="warning"
                  title={al.substance}
                  detail={`${al.severity} · ${al.reaction}`}
                  menu={
                    <M3ActionMenu
                      ariaLabel={L(locale, `Actions for ${al.substance}`, `إجراءات ${al.substance}`)}
                      items={[
                        {
                          id: "remove",
                          label: L(locale, "Remove Allergy", "إزالة الحساسية"),
                          icon: "delete",
                          danger: true,
                          onClick: () => setRemoveAllergy(al),
                        },
                      ]}
                    />
                  }
                />
              ))}
            </div>
          </M3Card>

          <M3Card
            variant="outlined"
            title={L(locale, "Chronic Conditions", "الحالات المزمنة")}
            aside={
              <M3Button variant="tonal" icon="add" onClick={() => setSheetOpen("condition")}>
                {L(locale, "Add Condition", "إضافة حالة")}
              </M3Button>
            }
          >
            <div className="grid gap-2.5">
              {conditions.map((c) => (
                <M3Row
                  key={c.id}
                  icon="monitor_heart"
                  title={c.name}
                  status={<M3StatusBadge status={c.status} locale={locale} />}
                  menu={
                    <M3ActionMenu
                      ariaLabel={L(locale, `Actions for ${c.name}`, `إجراءات ${c.name}`)}
                      items={[
                        {
                          id: "toggle",
                          label: c.status === "Active" ? L(locale, "Mark Resolved", "تمييز كمحلولة") : L(locale, "Reopen Condition", "إعادة فتح الحالة"),
                          icon: "check_circle",
                          onClick: () => {
                            const next = c.status === "Active" ? "Completed" : "Active";
                            setConditions((prev) => prev.map((x) => (x.id === c.id ? { ...x, status: next } : x)));
                            showToast(L(locale, `Updated ${c.name}`, `تم تحديث ${c.name}`));
                          },
                        },
                      ]}
                    />
                  }
                />
              ))}
            </div>
          </M3Card>
        </div>

        <M3Card variant="outlined" title={L(locale, "Active Medications & Quick Actions", "الأدوية النشطة والإجراءات")}>
          <div className="grid gap-3">
            <M3Row icon="medication" title="Atorvastatin 20 mg" detail="1 tablet nightly · Started Jan 2026" status={<M3StatusBadge status="Active" locale={locale} />} />
            <div className="flex flex-wrap gap-2">
              <Link href="/doctor/prescriptions">
                <M3Button variant="filled" icon="medication">{L(locale, "Write Prescription", "كتابة وصفة")}</M3Button>
              </Link>
              <Link href="/doctor/care-plans">
                <M3Button variant="tonal" icon="folder">{L(locale, "Care Plan", "خطة رعاية")}</M3Button>
              </Link>
              <Link href="/doctor/labs">
                <M3Button variant="outlined" icon="science">{L(locale, "Order Lab", "طلب تحليل")}</M3Button>
              </Link>
            </div>
          </div>
        </M3Card>
      </div>

      <M3BottomSheet
        open={sheetOpen === "allergy"}
        onClose={() => setSheetOpen(null)}
        title={L(locale, "Document Allergy", "توثيق حساسية جديدة")}
      >
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Allergen / Drug", "المادة أو الدواء")} value={substance} onChange={(e) => setSubstance(e.target.value)} />
          <M3Select label={L(locale, "Severity", "الشدة")} value={severity} onChange={(e) => setSeverity(e.target.value)}>
            <option value="Mild">{L(locale, "Mild", "خفيفة")}</option>
            <option value="Moderate">{L(locale, "Moderate", "متوسطة")}</option>
            <option value="Severe">{L(locale, "Severe", "شديدة")}</option>
          </M3Select>
          <M3TextField label={L(locale, "Reaction", "الأعراض")} value={reaction} onChange={(e) => setReaction(e.target.value)} />
          <M3Button
            variant="filled"
            disabled={!substance.trim()}
            onClick={() => {
              setAllergies((prev) => [...prev, { id: `al-${Date.now()}`, substance: substance.trim(), severity, reaction: reaction.trim() || "Documented reaction" }]);
              setSubstance("");
              setReaction("");
              setSheetOpen(null);
              showToast(L(locale, "Allergy recorded on patient chart", "تم توثيق الحساسية في ملف المريض"));
            }}
          >
            {L(locale, "Save Allergy", "حفظ الحساسية")}
          </M3Button>
        </div>
      </M3BottomSheet>

      <M3BottomSheet
        open={sheetOpen === "condition"}
        onClose={() => setSheetOpen(null)}
        title={L(locale, "Add Chronic Condition", "إضافة حالة مزمنة")}
      >
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Condition Name", "اسم الحالة")} value={conditionName} onChange={(e) => setConditionName(e.target.value)} />
          <M3Button
            variant="filled"
            disabled={!conditionName.trim()}
            onClick={() => {
              setConditions((prev) => [...prev, { id: `c-${Date.now()}`, name: conditionName.trim(), status: "Active" }]);
              setConditionName("");
              setSheetOpen(null);
              showToast(L(locale, "Condition added to patient chart", "تمت إضافة الحالة لملف المريض"));
            }}
          >
            {L(locale, "Save Condition", "حفظ الحالة")}
          </M3Button>
        </div>
      </M3BottomSheet>

      <M3Dialog
        open={removeAllergy !== null}
        onClose={() => setRemoveAllergy(null)}
        icon="warning"
        destructive
        title={L(locale, "Remove Documented Allergy?", "إزالة الحساسية الموثقة؟")}
        confirmLabel={L(locale, "Remove", "إزالة")}
        cancelLabel={L(locale, "Keep", "إبقاء")}
        onConfirm={() => {
          if (!removeAllergy) return;
          setAllergies((prev) => prev.filter((a) => a.id !== removeAllergy.id));
          showToast(L(locale, `Removed ${removeAllergy.substance} allergy`, `تمت إزالة حساسية ${removeAllergy.substance}`));
          setRemoveAllergy(null);
        }}
      >
        <p>{L(locale, `Confirm removing ${removeAllergy?.substance} from this patient's active allergy list.`, `تأكيد إزالة ${removeAllergy?.substance} من قائمة الحساسية النشطة.`)}</p>
      </M3Dialog>
    </M3AppShell>
  );
}

"use client";

import React, { useState } from "react";
import {
  M3ActionMenu,
  M3Button,
  M3Card,
  M3Row,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
export { DoctorAsyncVisitsScreen } from "./DoctorAsyncVisitsScreen";
export {
  DoctorFollowUpInboxScreen,
  DoctorPayoutsScreen,
} from "./DoctorInboxPayoutsScreens";
export { DoctorPatientChartScreen } from "./DoctorPatientChartScreen";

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

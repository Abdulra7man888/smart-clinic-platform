"use client";

import React, { useState } from "react";
import {
  M3ActionMenu,
  M3Badge,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3Dialog,
  M3Row,
  M3Select,
  M3StatsGrid,
  M3StatusBadge,
  M3Switch,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

interface NurseTask {
  id: string;
  patient: string;
  task: string;
  priority: "High" | "Medium" | "Low";
  done: boolean;
}

export function NurseCareTasksScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const ar = locale === "ar";

  const [tasks, setTasks] = useState<NurseTask[]>([
    { id: "t1", patient: "Sara Al-Mansour", task: "Recheck resting blood pressure before Cardiology consult", priority: "High", done: false },
    { id: "t2", patient: "Faisal Al-Qahtani", task: "Confirm fasting status for cholesterol blood draw", priority: "Medium", done: true },
    { id: "t3", patient: "Nadia Al-Mutairi", task: "Upload ECG strip PDF to pre-visit record", priority: "Medium", done: false },
  ]);

  const [sheetOpen, setSheetOpen] = useState(false);
  const [editing, setEditing] = useState<NurseTask | null>(null);
  const [patient, setPatient] = useState("");
  const [taskDesc, setTaskDesc] = useState("");
  const [priority, setPriority] = useState<NurseTask["priority"]>("Medium");
  const [deleteTarget, setDeleteTarget] = useState<NurseTask | null>(null);

  const openCreate = () => {
    setEditing(null);
    setPatient("");
    setTaskDesc("");
    setPriority("Medium");
    setSheetOpen(true);
  };

  const openEdit = (t: NurseTask) => {
    setEditing(t);
    setPatient(t.patient);
    setTaskDesc(t.task);
    setPriority(t.priority);
    setSheetOpen(true);
  };

  const saveTask = () => {
    if (!patient.trim() || !taskDesc.trim()) return;
    if (editing) {
      setTasks((prev) =>
        prev.map((x) =>
          x.id === editing.id ? { ...x, patient: patient.trim(), task: taskDesc.trim(), priority } : x,
        ),
      );
      showToast(ar ? "تم تحديث مهمة التمريض" : "Care task updated");
    } else {
      setTasks((prev) => [
        { id: `t-${Date.now()}`, patient: patient.trim(), task: taskDesc.trim(), priority, done: false },
        ...prev,
      ]);
      showToast(ar ? "تمت إضافة مهمة جديدة" : "Care task added");
    }
    setSheetOpen(false);
  };

  const toggleDone = (item: NurseTask, checked: boolean) => {
    setTasks((prev) => prev.map((x) => (x.id === item.id ? { ...x, done: checked } : x)));
    showToast({
      message: checked
        ? ar
          ? `اكتملت مهمة ${item.patient}`
          : `Completed task for ${item.patient}`
        : ar
          ? `أُعيد فتح مهمة ${item.patient}`
          : `Reopened task for ${item.patient}`,
      actionLabel: ar ? "تراجع" : "Undo",
      onAction: () =>
        setTasks((prev) => prev.map((x) => (x.id === item.id ? { ...x, done: !checked } : x))),
    });
  };

  const confirmDelete = () => {
    if (!deleteTarget) return;
    const removed = deleteTarget;
    setTasks((prev) => prev.filter((x) => x.id !== removed.id));
    setDeleteTarget(null);
    showToast({
      message: ar ? `تم حذف مهمة ${removed.patient}` : `Deleted task for ${removed.patient}`,
      actionLabel: ar ? "تراجع" : "Undo",
      onAction: () => setTasks((prev) => [removed, ...prev]),
    });
  };

  const remaining = tasks.filter((t) => !t.done).length;

  return (
    <M3AppShell title={ar ? "مهام المتابعة التمريضية" : "Follow-Up Tasks"} activePath="/nurse/care-tasks">
      <div className="grid gap-4">
        <M3StatsGrid
          items={[
            { label: ar ? "مهام مفتوحة" : "Open Tasks", value: remaining, detail: ar ? "الوردية الحالية" : "Current shift", tone: "warning" },
            { label: ar ? "مكتملة اليوم" : "Completed Today", value: tasks.length - remaining, detail: ar ? "تم توثيقها" : "Documented", tone: "success" },
            { label: ar ? "غرف جاهزة" : "Rooms Ready", value: "5 / 6", detail: ar ? "تجهيز الفرز" : "Triage prep", tone: "primary" },
            { label: ar ? "متوسط وقت الفرز" : "Avg Triage Time", value: "6m", detail: ar ? "ضمن الهدف" : "On target" },
          ]}
        />

        <M3Card
          variant="outlined"
          title={ar ? "قائمة مهام التمريض" : "Shift Task Queue"}
          aside={
            <div className="flex items-center gap-2">
              <M3Badge tone="primary">{tasks.length}</M3Badge>
              <M3Button variant="filled" icon="add" onClick={openCreate}>
                {ar ? "إضافة مهمة" : "New Task"}
              </M3Button>
            </div>
          }
        >
          <div className="grid gap-3">
            {tasks.map((item) => (
              <M3Row
                key={item.id}
                icon="monitor_heart"
                title={item.patient}
                detail={`${item.task} · ${ar ? "الأولوية" : "Priority"}: ${item.priority}`}
                status={<M3StatusBadge status={item.done ? "Completed" : "Waiting"} locale={locale} />}
                menu={
                  <M3ActionMenu
                    ariaLabel={ar ? `إجراءات مهمة ${item.patient}` : `Actions for ${item.patient}`}
                    items={[
                      { id: "edit", label: ar ? "تعديل المهمة" : "Edit Task", icon: "edit", onClick: () => openEdit(item) },
                      { id: "delete", label: ar ? "حذف المهمة" : "Delete Task", icon: "delete", danger: true, onClick: () => setDeleteTarget(item) },
                    ]}
                  />
                }
                actions={
                  <M3Switch
                    label={item.done ? (ar ? "مكتملة" : "Completed") : ar ? "تمييز كمكتملة" : "Mark complete"}
                    checked={item.done}
                    onChange={(checked) => toggleDone(item, checked)}
                    className="min-h-0 w-auto gap-3 py-0"
                  />
                }
              />
            ))}
          </div>
        </M3Card>

        <M3BottomSheet
          open={sheetOpen}
          onClose={() => setSheetOpen(false)}
          title={editing ? (ar ? "تعديل مهمة تمريض" : "Edit Care Task") : ar ? "مهمة تمريض جديدة" : "New Care Task"}
        >
          <div className="grid gap-3">
            <M3TextField
              label={ar ? "اسم المريض" : "Patient Name"}
              value={patient}
              onChange={(e) => setPatient(e.target.value)}
            />
            <M3TextField
              label={ar ? "وصف المهمة" : "Task Description"}
              value={taskDesc}
              onChange={(e) => setTaskDesc(e.target.value)}
            />
            <M3Select
              label={ar ? "الأولوية" : "Priority"}
              value={priority}
              onChange={(e) => setPriority(e.target.value as NurseTask["priority"])}
            >
              <option value="High">{ar ? "عالية" : "High"}</option>
              <option value="Medium">{ar ? "متوسطة" : "Medium"}</option>
              <option value="Low">{ar ? "منخفضة" : "Low"}</option>
            </M3Select>
            <div className="flex gap-2 pt-2">
              <M3Button variant="outlined" fullWidth onClick={() => setSheetOpen(false)}>
                {ar ? "إلغاء" : "Cancel"}
              </M3Button>
              <M3Button
                variant="filled"
                fullWidth
                disabled={!patient.trim() || !taskDesc.trim()}
                onClick={saveTask}
              >
                {ar ? "حفظ" : "Save Task"}
              </M3Button>
            </div>
          </div>
        </M3BottomSheet>

        <M3Dialog
          open={deleteTarget !== null}
          onClose={() => setDeleteTarget(null)}
          icon="delete"
          destructive
          title={ar ? "حذف المهمة؟" : "Delete Care Task?"}
          confirmLabel={ar ? "حذف" : "Delete"}
          cancelLabel={ar ? "إلغاء" : "Cancel"}
          onConfirm={confirmDelete}
        >
          <p>
            {ar
              ? `هل تريد حذف مهمة المتابعة الخاصة بـ ${deleteTarget?.patient}؟`
              : `Delete the follow-up task for ${deleteTarget?.patient}?`}
          </p>
        </M3Dialog>
      </div>
    </M3AppShell>
  );
}

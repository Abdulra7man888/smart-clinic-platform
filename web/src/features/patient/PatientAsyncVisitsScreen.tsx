"use client";

import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  M3ActionMenu,
  M3Badge,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3Chip,
  M3Dialog,
  M3Row,
  M3SafetyBanner,
  M3Select,
  M3StateView,
  M3TextField,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import {
  asyncStatusBadgeTone,
  asyncStatusLabel,
  canCancelAsyncConsultation,
  formatRelativeDeadline,
  severityLabel,
  type AsyncConsultationDto,
  type AsyncConsultationStatus,
  type TriageSeverity,
} from "@/features/consultations/asyncTypes";
import type { DoctorDiscoveryCardDto } from "@/features/scheduling/types";
import { L, PatientShell } from "./patient-shared";

interface DiscoveryDoctorOption {
  id: string;
  clinic_id: string;
  branch_id: string;
  department_id?: string | null;
  full_name: string;
  full_name_ar?: string | null;
  specialty: string;
}

/**
 * SCR-018 — Patient Store-and-Forward Async E-Visits (`/patient/async-visits`).
 * Wired to live `GET/POST /async-consultations` and `POST /async-consultations/{id}/cancel`.
 */
export function PatientAsyncVisitsScreen() {
  const { locale } = useI18n();
  const { accessToken, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { showToast } = useToast();

  const [items, setItems] = useState<AsyncConsultationDto[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [statusFilter, setStatusFilter] = useState<"All" | AsyncConsultationStatus>("All");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [sheetOpen, setSheetOpen] = useState(false);
  const [doctors, setDoctors] = useState<DiscoveryDoctorOption[]>([]);
  const [selectedDoctorId, setSelectedDoctorId] = useState("");
  const [chiefComplaint, setChiefComplaint] = useState("");
  const [symptomDescription, setSymptomDescription] = useState("");
  const [symptomDuration, setSymptomDuration] = useState("");
  const [severity, setSeverity] = useState<TriageSeverity>("Moderate");
  const [submitting, setSubmitting] = useState(false);
  const [cancelTarget, setCancelTarget] = useState<AsyncConsultationDto | null>(null);
  const [cancelling, setCancelling] = useState(false);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadConsultations = useCallback(async () => {
    if (isHydrating || !accessToken) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const qs = statusFilter === "All" ? "?limit=30" : `?status=${statusFilter}&limit=30`;
      const res = await apiRequest<{ data: AsyncConsultationDto[] }>(
        `/async-consultations${qs}`,
        { ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
      );
      setItems(res.data.data);
      setSelectedId((prev) =>
        prev && res.data.data.some((i) => i.id === prev)
          ? prev
          : (res.data.data[0]?.id ?? null),
      );
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale, statusFilter]);

  useEffect(() => {
    void loadConsultations();
  }, [loadConsultations]);

  const loadDoctorsForForm = useCallback(async () => {
    if (doctors.length > 0) return;
    try {
      const res = await apiRequest<{ data: DoctorDiscoveryCardDto[] }>(
        "/discovery/doctors?limit=20",
        {
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      const mapped: DiscoveryDoctorOption[] = (res.data.data ?? [])
        .filter((doc) => doc.branches?.length > 0)
        .map((doc) => {
          const primaryBranch = doc.branches[0];
          const primaryDept = doc.departments?.[0];
          return {
            id: doc.id,
            clinic_id: primaryBranch.clinic_id,
            branch_id: primaryBranch.id,
            department_id: primaryDept?.id ?? null,
            full_name: doc.full_name,
            full_name_ar: doc.full_name_ar ?? null,
            specialty:
              (locale === "ar" ? primaryDept?.name_ar : primaryDept?.name) ??
              primaryDept?.name ??
              L(locale, "General", "عام"),
          };
        });
      setDoctors(mapped);
      if (mapped[0]) setSelectedDoctorId(mapped[0].id);
    } catch {
      // Doctor discovery fallback handled gracefully when form opens
    }
  }, [doctors.length, locale]);

  const handleSelectConsultation = useCallback(
    async (id: string) => {
      setSelectedId(id);
      if (!accessToken) return;
      try {
        const res = await apiRequest<AsyncConsultationDto>(`/async-consultations/${id}`, {
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        });
        setItems((prev) => prev.map((it) => (it.id === res.data.id ? res.data : it)));
      } catch {
        // Keep cached list summary if background refresh fails
      }
    },
    [accessToken],
  );

  const selected = useMemo(
    () => items.find((i) => i.id === selectedId) ?? items[0] ?? null,
    [items, selectedId],
  );

  const handleCreate = async () => {
    const doc = doctors.find((d) => d.id === selectedDoctorId);
    if (!doc) {
      showToast(L(locale, "Please choose a doctor first", "يرجى اختيار طبيب أولاً"));
      return;
    }
    setSubmitting(true);
    try {
      const res = await apiRequest<AsyncConsultationDto>("/async-consultations", {
        method: "POST",
        body: {
          clinic_id: doc.clinic_id,
          branch_id: doc.branch_id,
          department_id: doc.department_id ?? null,
          doctor_id: doc.id,
          chief_complaint: chiefComplaint.trim(),
          symptom_description: symptomDescription.trim(),
          symptom_duration: symptomDuration.trim() || null,
          severity,
          attachment_ids: [],
        },
        ctx: { ...headersRef.current(), idempotencyKey: `async-${Date.now()}` },
        onTokenRefreshed: applyAuthRef.current,
      });
      setItems((prev) => [res.data, ...prev]);
      setSelectedId(res.data.id);
      setChiefComplaint("");
      setSymptomDescription("");
      setSymptomDuration("");
      setSheetOpen(false);
      showToast(L(locale, "Message visit submitted to your doctor", "تم إرسال الاستشارة الكتابية للطبيب"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSubmitting(false);
    }
  };

  const handleConfirmCancel = async () => {
    if (!cancelTarget) return;
    setCancelling(true);
    try {
      const res = await apiRequest<AsyncConsultationDto>(
        `/async-consultations/${cancelTarget.id}/cancel`,
        {
          method: "POST",
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      setItems((prev) => prev.map((it) => (it.id === res.data.id ? res.data : it)));
      setCancelTarget(null);
      showToast(L(locale, "Message visit cancelled", "تم إلغاء الاستشارة الكتابية"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setCancelling(false);
    }
  };

  return (
    <PatientShell
      activePath="/patient/appointments"
      title={L(locale, "Message Visits", "الاستشارات الكتابية")}
      topAction={
        <M3Button
          variant="filled"
          icon="add"
          onClick={() => {
            setSheetOpen(true);
            void loadDoctorsForForm();
          }}
        >
          {L(locale, "New Message Visit", "استشارة كتابية جديدة")}
        </M3Button>
      }
    >
      <div className="grid min-w-0 gap-4">
        <div className="flex flex-wrap items-center gap-2">
          {(["All", "Submitted", "AwaitingPatientInfo", "Responded", "Completed"] as const).map(
            (st) => (
              <M3Chip
                key={st}
                selected={statusFilter === st}
                onClick={() => setStatusFilter(st)}
              >
                {st === "All" ? L(locale, "All", "الكل") : asyncStatusLabel(st, locale)}
              </M3Chip>
            ),
          )}
        </div>

        {error && (
          <M3SafetyBanner
            variant="warning"
            title={L(locale, "Could not load message visits", "تعذّر تحميل الاستشارات الكتابية")}
            description={error}
          />
        )}

        {loading ? (
          <M3StateView
            variant="loading"
            title={L(locale, "Loading your message visits…", "جارٍ تحميل الاستشارات الكتابية…")}
          />
        ) : items.length === 0 ? (
          <M3StateView
            variant="empty"
            title={L(locale, "No message visits yet", "لا توجد استشارات كتابية بعد")}
            description={L(
              locale,
              "Submit symptoms and questions asynchronously for a doctor review within your clinic's response window.",
              "أرسل أعراضك واستفساراتك كتابيًا ليراجعها الطبيب خلال وقت الاستجابة المحدد.",
            )}
            actionLabel={L(locale, "Start Message Visit", "بدء استشارة كتابية")}
            onAction={() => {
              setSheetOpen(true);
              void loadDoctorsForForm();
            }}
          />
        ) : (
          <div className="grid min-w-0 gap-4 @min-[860px]:grid-cols-[minmax(0,1fr)_minmax(0,1.6fr)]">
            <M3Card
              variant="outlined"
              title={L(locale, "Your Submissions", "استشاراتك المرسلة")}
              aside={<M3Badge tone="neutral">{items.length}</M3Badge>}
            >
              <div className="grid gap-2.5">
                {items.map((item) => (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => void handleSelectConsultation(item.id)}
                    className={`w-full rounded-m3-md border p-3 text-start transition-colors ${
                      selected?.id === item.id
                        ? "border-primary bg-primary-container/25"
                        : "border-outline-variant bg-surface-container-low hover:bg-surface-container"
                    }`}
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span className="text-title-sm font-medium text-on-surface">
                        {item.chief_complaint}
                      </span>
                      <M3Badge tone={asyncStatusBadgeTone(item.status)}>
                        {asyncStatusLabel(item.status, locale)}
                      </M3Badge>
                    </div>
                    <p className="mt-1 text-body-sm text-on-surface-variant">
                      {item.consultation_number} · {severityLabel(item.severity, locale)} ·{" "}
                      {L(locale, "Target reply", "الرد المتوقع")}{" "}
                      {formatRelativeDeadline(item.sla_due_at, locale)}
                    </p>
                  </button>
                ))}
              </div>
            </M3Card>

            {selected && (
              <M3Card
                variant="outlined"
                title={selected.chief_complaint}
                aside={
                  <div className="flex items-center gap-2">
                    <M3Badge tone={asyncStatusBadgeTone(selected.status)}>
                      {asyncStatusLabel(selected.status, locale)}
                    </M3Badge>
                    {canCancelAsyncConsultation(selected.status) && (
                      <M3ActionMenu
                        ariaLabel={L(locale, "Message visit actions", "إجراءات الاستشارة")}
                        items={[
                          {
                            id: "cancel",
                            label: L(locale, "Cancel Request", "إلغاء الطلب"),
                            icon: "delete",
                            danger: true,
                            onClick: () => setCancelTarget(selected),
                          },
                        ]}
                      />
                    )}
                  </div>
                }
              >
                <div className="grid gap-3">
                  <p className="text-body-sm text-on-surface-variant">
                    {selected.consultation_number} · {severityLabel(selected.severity, locale)}
                  </p>
                  <M3Row
                    icon="chat"
                    title={L(locale, "Submitted Symptoms", "الأعراض المرسلة")}
                    detail={selected.symptom_description}
                  />
                  {selected.symptom_duration && (
                    <M3Row
                      icon="schedule"
                      title={L(locale, "Duration", "المدة")}
                      detail={selected.symptom_duration}
                    />
                  )}
                  <M3Row
                    icon="notifications"
                    title={L(locale, "Response Target", "وقت الاستجابة المتوقع")}
                    detail={formatRelativeDeadline(selected.sla_due_at, locale)}
                  />
                  {selected.doctor_response ? (
                    <M3SafetyBanner
                      variant="info"
                      title={L(locale, "Clinician Response", "رد الطبيب")}
                      description={selected.doctor_response}
                    />
                  ) : (
                    <M3SafetyBanner
                      variant="info"
                      title={L(locale, "Waiting for Doctor Review", "بانتظار مراجعة الطبيب")}
                      description={L(
                        locale,
                        "For urgent or worsening symptoms, book a live visit or contact emergency care immediately.",
                        "في حال تفاقم الأعراض أو الحالات الطارئة، يرجى حجز استشارة فورية أو الاتصال بالطوارئ.",
                      )}
                    />
                  )}
                </div>
              </M3Card>
            )}
          </div>
        )}
      </div>

      <M3BottomSheet
        open={sheetOpen}
        onClose={() => setSheetOpen(false)}
        title={L(locale, "Submit New Message Visit", "إرسال استشارة كتابية جديدة")}
      >
        <div className="grid gap-3">
          <M3Select
            label={L(locale, "Doctor", "الطبيب")}
            value={selectedDoctorId}
            onChange={(e) => setSelectedDoctorId(e.target.value)}
          >
            {doctors.length === 0 && (
              <option value="">{L(locale, "Loading doctors…", "جارٍ تحميل الأطباء…")}</option>
            )}
            {doctors.map((d) => (
              <option key={d.id} value={d.id}>
                {locale === "ar" && d.full_name_ar ? d.full_name_ar : d.full_name} · {d.specialty}
              </option>
            ))}
          </M3Select>
          <M3TextField
            label={L(locale, "Chief Complaint", "الشكوى الرئيسية")}
            value={chiefComplaint}
            onChange={(e) => setChiefComplaint(e.target.value)}
            placeholder={L(locale, "e.g. Persistent dry cough", "مثال: سعال جاف مستمر")}
          />
          <M3TextField
            label={L(locale, "Symptom Details", "تفاصيل الأعراض")}
            value={symptomDescription}
            onChange={(e) => setSymptomDescription(e.target.value)}
            placeholder={L(
              locale,
              "Describe symptoms, triggers, and medications tried…",
              "صف الأعراض ومدتها والأدوية المستخدمة…",
            )}
          />
          <div className="grid gap-3 @min-[520px]:grid-cols-2">
            <M3TextField
              label={L(locale, "Duration (Optional)", "المدة (اختياري)")}
              value={symptomDuration}
              onChange={(e) => setSymptomDuration(e.target.value)}
              placeholder={L(locale, "e.g. 3 days", "مثال: ٣ أيام")}
            />
            <M3Select
              label={L(locale, "Severity", "الشدة")}
              value={severity}
              onChange={(e) => setSeverity(e.target.value as TriageSeverity)}
            >
              <option value="Mild">{severityLabel("Mild", locale)}</option>
              <option value="Moderate">{severityLabel("Moderate", locale)}</option>
              <option value="Severe">{severityLabel("Severe", locale)}</option>
              <option value="Critical">{severityLabel("Critical", locale)}</option>
            </M3Select>
          </div>
          <M3Button
            variant="filled"
            disabled={
              submitting ||
              !selectedDoctorId ||
              chiefComplaint.trim().length < 3 ||
              symptomDescription.trim().length < 10
            }
            onClick={() => void handleCreate()}
          >
            {submitting
              ? L(locale, "Submitting…", "جارٍ الإرسال…")
              : L(locale, "Submit Message Visit", "إرسال الاستشارة")}
          </M3Button>
        </div>
      </M3BottomSheet>

      <M3Dialog
        open={cancelTarget !== null}
        onClose={() => setCancelTarget(null)}
        icon="warning"
        destructive
        title={L(locale, "Cancel Message Visit?", "إلغاء الاستشارة الكتابية؟")}
        confirmLabel={
          cancelling ? L(locale, "Cancelling…", "جارٍ الإلغاء…") : L(locale, "Cancel Request", "تأكيد الإلغاء")
        }
        cancelLabel={L(locale, "Keep Open", "إبقاء الطلب")}
        onConfirm={() => void handleConfirmCancel()}
      >
        <p>
          {L(
            locale,
            `Cancel "${cancelTarget?.chief_complaint ?? ""}" before doctor review?`,
            `هل تريد إلغاء طلب "${cancelTarget?.chief_complaint ?? ""}" قبل مراجعة الطبيب؟`,
          )}
        </p>
      </M3Dialog>
    </PatientShell>
  );
}

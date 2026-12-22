"use client";

import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  M3Badge,
  M3Card,
  M3ChatThread,
  M3Chip,
  M3Row,
  M3SafetyBanner,
  M3Select,
  M3StateView,
  type M3ChatMessage,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import {
  asyncStatusBadgeTone,
  asyncStatusLabel,
  formatRelativeDeadline,
  severityLabel,
  type AsyncConsultationDto,
  type AsyncConsultationStatus,
  type AsyncRespondStatus,
} from "@/features/consultations/asyncTypes";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

function formatShortTime(iso: string | null): string {
  if (!iso) return "";
  try {
    return new Date(iso).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  } catch {
    return "";
  }
}

/**
 * SCR-035 — Doctor Async E-Visits Queue & Clinical Response (`/doctor/async-visits`).
 * Wired to live `GET /async-consultations?assigned_to=me`, `GET /async-consultations/{id}`,
 * and `POST /async-consultations/{id}/respond` (which atomically creates/links an Encounter).
 */
export function DoctorAsyncVisitsScreen() {
  const { locale } = useI18n();
  const { accessToken, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { showToast } = useToast();

  const [items, setItems] = useState<AsyncConsultationDto[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [statusFilter, setStatusFilter] = useState<"All" | AsyncConsultationStatus>("All");
  const [nextStatus, setNextStatus] = useState<AsyncRespondStatus>("Completed");
  const [loading, setLoading] = useState(true);
  const [responding, setResponding] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadQueue = useCallback(async () => {
    if (isHydrating || !accessToken) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const statusPart = statusFilter === "All" ? "" : `&status=${statusFilter}`;
      const res = await apiRequest<{ data: AsyncConsultationDto[] }>(
        `/async-consultations?assigned_to=me&limit=30${statusPart}`,
        { ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
      );
      setItems(res.data.data);
      setSelectedId((prev) =>
        prev && res.data.data.some((it) => it.id === prev)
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
    void loadQueue();
  }, [loadQueue]);

  const selected = useMemo(
    () => items.find((i) => i.id === selectedId) ?? items[0] ?? null,
    [items, selectedId],
  );

  const handleSelectItem = useCallback(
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
        // Keep cached queue summary if detail refresh fails
      }
    },
    [accessToken],
  );

  const threadMessages = useMemo<M3ChatMessage[]>(() => {
    if (!selected) return [];
    const list: M3ChatMessage[] = [
      {
        id: `${selected.id}-symptom`,
        sender: L(locale, "Patient Submission", "طلب المريض"),
        body: `${selected.chief_complaint}\n${selected.symptom_description}${
          selected.symptom_duration
            ? `\n(${L(locale, "Duration", "المدة")}: ${selected.symptom_duration})`
            : ""
        }`,
        time: formatShortTime(selected.submitted_at),
        outgoing: false,
      },
    ];
    if (selected.doctor_response) {
      list.push({
        id: `${selected.id}-reply`,
        sender: L(locale, "You (Clinician)", "أنت (الطبيب)"),
        body: selected.doctor_response,
        time: formatShortTime(selected.responded_at),
        outgoing: true,
      });
    }
    return list;
  }, [locale, selected]);

  const handleRespond = async (text: string) => {
    if (!selected) return;
    setResponding(true);
    try {
      const res = await apiRequest<AsyncConsultationDto>(
        `/async-consultations/${selected.id}/respond`,
        {
          method: "POST",
          body: { doctor_response: text, next_status: nextStatus },
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      setItems((prev) => prev.map((it) => (it.id === res.data.id ? res.data : it)));
      showToast(
        L(
          locale,
          "Clinical response recorded and encounter linked",
          "تم حفظ الرد الطبي وربطه بملف الزيارة",
        ),
      );
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setResponding(false);
    }
  };

  const isTerminal =
    selected?.status === "Completed" || selected?.status === "Cancelled";

  return (
    <M3AppShell
      title={L(locale, "Message Consultations", "الاستشارات الكتابية")}
      activePath="/doctor/async-visits"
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
            title={L(locale, "Could not load message queue", "تعذّر تحميل قائمة الاستشارات")}
            description={error}
          />
        )}

        {loading ? (
          <M3StateView
            variant="loading"
            title={L(locale, "Loading assigned message visits…", "جارٍ تحميل الاستشارات الكتابية…")}
          />
        ) : items.length === 0 ? (
          <M3StateView
            variant="empty"
            title={L(locale, "No message consultations in queue", "لا توجد استشارات كتابية حاليًا")}
            description={L(
              locale,
              "New patient store-and-forward requests assigned to you will appear here with SLA deadlines.",
              "ستظهر هنا الاستشارات الكتابية الجديدة المسندة إليك مع أوقات الاستجابة المستهدفة.",
            )}
          />
        ) : (
          <div className="grid min-w-0 gap-4 @min-[900px]:grid-cols-[minmax(0,1fr)_minmax(0,1.8fr)]">
            <M3Card
              variant="outlined"
              title={L(locale, "Assigned Queue", "القائمة المسندة")}
              aside={<M3Badge tone="neutral">{items.length}</M3Badge>}
            >
              <div className="grid gap-2.5">
                {items.map((item) => (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => void handleSelectItem(item.id)}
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
                      {L(locale, "Due", "الاستحقاق")}{" "}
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
                  <M3Badge tone={asyncStatusBadgeTone(selected.status)}>
                    {asyncStatusLabel(selected.status, locale)}
                  </M3Badge>
                }
              >
                <div className="grid gap-3">
                  <p className="text-body-sm text-on-surface-variant">
                    {selected.consultation_number} · {severityLabel(selected.severity, locale)}
                  </p>
                  <div className="grid gap-2 @min-[600px]:grid-cols-2">
                    <M3Row
                      icon="schedule"
                      title={L(locale, "Response Deadline", "موعد الاستجابة")}
                      detail={formatRelativeDeadline(selected.sla_due_at, locale)}
                    />
                    <M3Select
                      label={L(locale, "Next Case Status", "الحالة بعد الرد")}
                      value={nextStatus}
                      disabled={isTerminal}
                      onChange={(e) => setNextStatus(e.target.value as AsyncRespondStatus)}
                    >
                      <option value="Completed">{asyncStatusLabel("Completed", locale)}</option>
                      <option value="Responded">{asyncStatusLabel("Responded", locale)}</option>
                      <option value="AwaitingPatientInfo">
                        {asyncStatusLabel("AwaitingPatientInfo", locale)}
                      </option>
                    </M3Select>
                  </div>

                  <M3ChatThread
                    messages={threadMessages}
                    disabled={isTerminal || responding}
                    onSend={(text) => void handleRespond(text)}
                    placeholder={
                      isTerminal
                        ? L(locale, "Consultation closed", "تم إغلاق الاستشارة")
                        : L(locale, "Write clinical guidance…", "اكتب التوجيه الطبي…")
                    }
                    sendLabel={L(locale, "Send clinical reply", "إرسال الرد الطبي")}
                    quickReplies={
                      isTerminal
                        ? undefined
                        : locale === "ar"
                          ? [
                              "القراءات مطمئنة، يرجى الاستمرار على الخطة العلاجية الحالية والمتابعة عند الحاجة.",
                              "يرجى تزويدي بدرجة الحرارة الحالية وأي أعراض مصاحبة قبل اعتماد العلاج.",
                            ]
                          : [
                              "Readings look reassuring — continue current plan and follow up if symptoms persist.",
                              "Please share your current temperature and any associated symptoms so I can advise.",
                            ]
                    }
                  />
                </div>
              </M3Card>
            )}
          </div>
        )}
      </div>
    </M3AppShell>
  );
}

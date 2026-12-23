"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import { M3Badge, M3Button, M3Card, M3Dialog, M3SafetyBanner } from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import type { AiTranscriptDto } from "@/lib/engagement-privacy-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * Live Consented AI Ambient Scribe Panel embedded inside SCR-031 (`/doctor/video/[sessionId]`).
 * Wired to `POST /video-sessions/{id}/ai-scribe/start`, `GET /video-sessions/{id}/ai-transcript`,
 * and `POST /video-sessions/{id}/ai-transcript/discard`.
 */
export function AiScribePanel({
  sessionId,
  onApplyDraft,
}: {
  sessionId: string;
  onApplyDraft: (text: string) => void;
}) {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [transcript, setTranscript] = useState<AiTranscriptDto | null>(null);
  const [busy, setBusy] = useState(false);
  const [discardOpen, setDiscardOpen] = useState(false);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const fetchTranscript = useCallback(async () => {
    if (isHydrating || !accessToken || !activeClinicId) return;
    try {
      const res = await apiRequest<AiTranscriptDto>(`/video-sessions/${sessionId}/ai-transcript`, {
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setTranscript(res.data);
    } catch {
      // 404 before scribe starts is expected
    }
  }, [accessToken, activeClinicId, isHydrating, sessionId]);

  useEffect(() => {
    void fetchTranscript();
  }, [fetchTranscript]);

  useEffect(() => {
    if (transcript?.status !== "Transcribing") return;
    const id = window.setInterval(() => {
      void fetchTranscript();
    }, 4000);
    return () => window.clearInterval(id);
  }, [fetchTranscript, transcript?.status]);

  const handleApproveConsent = async () => {
    setBusy(true);
    try {
      await apiRequest(`/video-sessions/${sessionId}/recording-consent`, {
        method: "POST",
        body: { consent_type: "AIScribe", accepted: true },
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      showToast(L(locale, "Doctor AI Scribe consent recorded", "تم توثيق موافقة الطبيب على المساعد الذكي"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleStart = async () => {
    setBusy(true);
    try {
      const res = await apiRequest<AiTranscriptDto>(`/video-sessions/${sessionId}/ai-scribe/start`, {
        method: "POST",
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setTranscript(res.data);
      showToast(L(locale, "AI Ambient Scribe started", "تم تشغيل المساعد السريري الذكي"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleDiscard = async () => {
    setBusy(true);
    try {
      const res = await apiRequest<AiTranscriptDto>(
        `/video-sessions/${sessionId}/ai-transcript/discard`,
        {
          method: "POST",
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      setTranscript(res.data);
      setDiscardOpen(false);
      showToast(L(locale, "AI draft discarded", "تم تجاهل مسودة المساعد الذكي"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleInsertDraft = () => {
    const d = transcript?.draft_soap_json;
    if (!d) return;
    const parts = [d.subjective, d.objective, d.assessment, d.plan]
      .filter((v): v is string => typeof v === "string" && v.trim().length > 0);
    if (parts.length > 0) {
      onApplyDraft(parts.join(" "));
      showToast(L(locale, "Draft inserted into visit notes", "تم إدراج المسودة في ملاحظات الزيارة"));
    }
  };

  const canStart = !transcript || transcript.status === "Failed" || transcript.status === "Discarded";
  const canDiscard = transcript && (transcript.status === "Transcribing" || transcript.status === "DraftReady" || transcript.status === "Failed");

  return (
    <>
      <M3Card
        variant="outlined"
        className="min-w-0"
        title={L(locale, "AI Clinical Scribe", "المساعد السريري الذكي")}
        aside={
          <M3Badge tone={transcript?.status === "DraftReady" ? "success" : transcript?.status === "Transcribing" ? "primary" : "neutral"}>
            {transcript?.status ?? L(locale, "Standby", "جاهز")}
          </M3Badge>
        }
      >
        <div className="grid gap-3">
          {!transcript || transcript.status === "Discarded" ? (
            <p className="text-body-sm text-on-surface-variant">
              {L(
                locale,
                "Generate an encrypted clinical note draft once both you and the patient approve AI Scribe consent.",
                "أنشئ مسودة ملاحظات سريرية مشفرة بعد موافقة الطبيب والمريض على المساعد الذكي.",
              )}
            </p>
          ) : transcript.status === "Transcribing" ? (
            <M3SafetyBanner
              variant="info"
              title={L(locale, "Transcribing consultation…", "جارٍ تفريغ الاستشارة…")}
              description={L(locale, "Draft sections will appear automatically once ready.", "ستظهر مسودة الملاحظات تلقائياً فور جاهزيتها.")}
            />
          ) : transcript.status === "Failed" ? (
            <M3SafetyBanner
              variant="warning"
              title={L(locale, "Draft generation failed", "تعذر إنشاء المسودة")}
              description={L(locale, "You can retry starting AI Scribe or discard this attempt.", "يمكنك إعادة تشغيل المساعد الذكي أو تجاهل هذه المحاولة.")}
            />
          ) : transcript.status === "DraftReady" && transcript.draft_soap_json ? (
            <div className="grid gap-1.5 rounded-m3-md bg-surface-container p-3 text-body-sm text-on-surface">
              {transcript.draft_soap_json.subjective && (
                <p><strong>{L(locale, "History:", "الشكوى:")}</strong> {transcript.draft_soap_json.subjective}</p>
              )}
              {transcript.draft_soap_json.assessment && (
                <p><strong>{L(locale, "Assessment:", "التقييم:")}</strong> {transcript.draft_soap_json.assessment}</p>
              )}
              {transcript.draft_soap_json.plan && (
                <p><strong>{L(locale, "Plan:", "الخطة:")}</strong> {transcript.draft_soap_json.plan}</p>
              )}
            </div>
          ) : null}

          <div className="flex flex-wrap gap-2">
            {canStart && (
              <>
                <M3Button variant="outlined" disabled={busy} onClick={() => void handleApproveConsent()}>
                  {L(locale, "Approve AI Consent", "موافقة المساعد الذكي")}
                </M3Button>
                <M3Button variant="tonal" disabled={busy} onClick={() => void handleStart()}>
                  {L(locale, "Start AI Scribe", "تشغيل المساعد الذكي")}
                </M3Button>
              </>
            )}
            {transcript?.status === "DraftReady" && (
              <M3Button variant="filled" onClick={handleInsertDraft}>
                {L(locale, "Insert into Notes", "إدراج في الملاحظات")}
              </M3Button>
            )}
            {canDiscard && (
              <M3Button variant="text" disabled={busy} onClick={() => setDiscardOpen(true)}>
                {L(locale, "Discard Draft", "تجاهل المسودة")}
              </M3Button>
            )}
          </div>
        </div>
      </M3Card>

      <M3Dialog
        open={discardOpen}
        onClose={() => setDiscardOpen(false)}
        icon="delete"
        destructive
        title={L(locale, "Discard AI Draft?", "تجاهل مسودة المساعد الذكي؟")}
        confirmLabel={busy ? L(locale, "Discarding…", "جارٍ الحذف…") : L(locale, "Discard", "تجاهل")}
        cancelLabel={L(locale, "Keep", "إبقاء")}
        onConfirm={() => void handleDiscard()}
      >
        <p className="text-body-sm text-on-surface-variant">
          {L(locale, "This clears the generated clinical draft for this video session.", "سيتم مسح المسودة السريرية المُنشأة لهذه الجلسة.")}
        </p>
      </M3Dialog>
    </>
  );
}

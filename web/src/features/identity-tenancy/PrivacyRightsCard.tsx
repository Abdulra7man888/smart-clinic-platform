"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  M3Badge,
  M3Button,
  M3Card,
  M3Dialog,
  M3Row,
  M3SafetyBanner,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import type { PresignedDownloadDto } from "@/lib/billing-api";
import type {
  PrivacyRequestDto,
  PrivacyRequestListResponseDto,
} from "@/lib/engagement-privacy-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { L } from "@/features/auth/auth-api";

/**
 * Live Privacy & Data Rights section embedded inside SCR-008 (`/account`).
 * Wired to `GET/POST /privacy/requests` and `GET /privacy/requests/{id}/download-url`.
 */
export function PrivacyRightsCard({
  patientId,
  externalAction,
  onExternalActionConsumed,
}: {
  patientId?: string | null;
  externalAction?: "DataExport" | "RightToErasure" | null;
  onExternalActionConsumed?: () => void;
}) {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [requests, setRequests] = useState<PrivacyRequestDto[]>([]);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [dialogType, setDialogType] = useState<"DataExport" | "RightToErasure" | null>(null);
  const [reauthPassword, setReauthPassword] = useState("");
  const [busy, setBusy] = useState(false);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadRequests = useCallback(async () => {
    if (isHydrating || !accessToken) return;
    setLoadError(null);
    try {
      const res = await apiRequest<PrivacyRequestListResponseDto>("/privacy/requests", {
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setRequests(res.data.data);
    } catch (err) {
      setLoadError(humanizeApiError(err, locale).detail);
    }
  }, [accessToken, isHydrating, locale]);

  useEffect(() => {
    void loadRequests();
  }, [loadRequests]);

  useEffect(() => {
    if (externalAction) {
      setDialogType(externalAction);
      setReauthPassword("");
      onExternalActionConsumed?.();
    }
  }, [externalAction, onExternalActionConsumed]);

  const handleSubmitRequest = async () => {
    if (!dialogType) return;
    setBusy(true);
    try {
      await apiRequest<PrivacyRequestDto>("/privacy/requests", {
        method: "POST",
        body: {
          request_type: dialogType,
          patient_id: patientId ?? null,
          reauth_password_or_otp: reauthPassword.trim() || undefined,
        },
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setDialogType(null);
      setReauthPassword("");
      showToast(
        dialogType === "DataExport"
          ? L(locale, "Data export request submitted", "تم تقديم طلب تصدير بياناتك")
          : L(locale, "Account erasure request submitted for review", "تم تقديم طلب حذف الحساب للمراجعة"),
      );
      await loadRequests();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleDownloadArchive = async (r: PrivacyRequestDto) => {
    try {
      const res = await apiRequest<PresignedDownloadDto>(`/privacy/requests/${r.id}/download-url`, {
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      if (typeof window !== "undefined") {
        window.open(res.data.download_url, "_blank", "noopener,noreferrer");
      }
      showToast(L(locale, "Opened secure data export download", "تم فتح رابط تحميل أرشيف البيانات"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    }
  };

  return (
    <>
      <M3Card
        variant="outlined"
        title={L(locale, "Data Privacy & Portability Requests", "طلبات الخصوصية ونقل البيانات")}
        aside={
          <div className="flex flex-wrap gap-1.5">
            <M3Button variant="tonal" icon="download" onClick={() => { setReauthPassword(""); setDialogType("DataExport"); }}>
              {L(locale, "Request Export", "طلب تصدير")}
            </M3Button>
            <M3Button variant="text" onClick={() => { setReauthPassword(""); setDialogType("RightToErasure"); }}>
              {L(locale, "Request Erasure", "طلب حذف")}
            </M3Button>
          </div>
        }
      >
        <div className="grid gap-2.5">
          {loadError ? (
            <M3SafetyBanner variant="critical" title={loadError} />
          ) : requests.length === 0 ? (
            <p className="text-body-sm text-on-surface-variant">
              {L(
                locale,
                "No privacy requests yet. You can request a portable copy of your records or submit a data erasure request.",
                "لا توجد طلبات خصوصية بعد. يمكنك طلب نسخة قابلة للنقل من بياناتك أو تقديم طلب محو للبيانات.",
              )}
            </p>
          ) : (
            requests.map((r) => (
              <M3Row
                key={r.id}
                icon={r.request_type === "DataExport" ? "download" : "delete"}
                title={
                  r.request_type === "DataExport"
                    ? L(locale, "Personal Data Export", "تصدير البيانات الشخصية")
                    : L(locale, "Account & Data Erasure", "طلب محو البيانات والحساب")
                }
                detail={
                  r.statutory_retention_note ??
                  L(
                    locale,
                    `Requested ${new Date(r.requested_at).toLocaleDateString()}`,
                    `تاريخ الطلب: ${new Date(r.requested_at).toLocaleDateString("ar-SA")}`,
                  )
                }
                status={
                  <span className="flex items-center gap-1.5">
                    <M3StatusBadge
                      status={r.status === "Completed" || r.status === "PartiallyRetained" ? "Completed" : r.status === "Rejected" ? "Failed" : "Pending"}
                      locale={locale}
                    />
                    {r.status === "PartiallyRetained" && (
                      <M3Badge tone="neutral">{L(locale, "Medical Records Archived", "السجلات الطبية مؤرشفة")}</M3Badge>
                    )}
                  </span>
                }
                actions={
                  r.request_type === "DataExport" && r.status === "Completed" ? (
                    <M3Button variant="tonal" icon="download" onClick={() => void handleDownloadArchive(r)}>
                      {L(locale, "Download Archive", "تحميل الأرشيف")}
                    </M3Button>
                  ) : undefined
                }
              />
            ))
          )}
        </div>
      </M3Card>

      <M3Dialog
        open={dialogType !== null}
        onClose={() => setDialogType(null)}
        icon={dialogType === "RightToErasure" ? "delete" : "download"}
        destructive={dialogType === "RightToErasure"}
        title={
          dialogType === "RightToErasure"
            ? L(locale, "Submit Account & Data Erasure Request?", "تقديم طلب محو البيانات والحساب؟")
            : L(locale, "Request Portable Data Export?", "طلب نسخة قابلة للنقل من بياناتك؟")
        }
        confirmLabel={busy ? L(locale, "Submitting…", "جارٍ الإرسال…") : L(locale, "Submit Request", "تأكيد الطلب")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => void handleSubmitRequest()}
      >
        <div className="grid gap-3">
          <p className="text-body-sm text-on-surface-variant">
            {dialogType === "RightToErasure"
              ? L(
                  locale,
                  "Your personal identity details will be anonymized once approved. Statutory medical records and tax invoices are archived per healthcare regulations (10 years).",
                  "سيتم إخفاء بياناتك التعريفية عند الموافقة، بينما تُحفظ السجلات الطبية والفواتير الضريبية وفق الأنظمة الصحية (١٠ سنوات).",
                )
              : L(
                  locale,
                  "We will prepare a secure encrypted archive of your profile, visits, and health documents and notify you when ready to download.",
                  "سنُعد أرشيفاً مشفراً لملفك وزياراتك ومستنداتك الصحية وسنُعلمك فور جاهزيته للتحميل.",
                )}
          </p>
          <M3TextField
            label={L(locale, "Confirm Password (Optional)", "تأكيد كلمة المرور (اختياري)")}
            type="password"
            value={reauthPassword}
            onChange={(e) => setReauthPassword(e.target.value)}
          />
        </div>
      </M3Dialog>
    </>
  );
}

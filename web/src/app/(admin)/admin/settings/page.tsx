"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  M3Badge,
  M3Card,
  M3Row,
  M3SafetyBanner,
  M3StateView,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest, type ConsentTemplateDto } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import {
  ClinicPolicyForm,
  PublishConsentForm,
  consentTypeLabel,
  formatConsentVersion,
} from "@/features/identity-tenancy/ClinicSettingsForm";
import type { ClinicDto } from "@/features/identity-tenancy/types";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

export default function AdminSettingsPage() {
  const { user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { locale } = useI18n();
  const { showToast } = useToast();

  const [clinic, setClinic] = useState<ClinicDto | null>(null);
  const [templates, setTemplates] = useState<ConsentTemplateDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadAll = useCallback(async () => {
    if (!user || !activeClinicId) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const ctx = headersRef.current();
      const [cRes, tRes] = await Promise.all([
        apiRequest<ClinicDto>(`/admin/clinics/${activeClinicId}/settings`, {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }),
        apiRequest<{ data: ConsentTemplateDto[] }>("/admin/consent-templates", {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }),
      ]);
      setClinic(cRes.data);
      setTemplates(tRes.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, locale, user]);

  useEffect(() => {
    if (!isHydrating) void loadAll();
  }, [isHydrating, loadAll]);

  const clinicDisplayName = clinic
    ? locale === "ar" && clinic.name_ar
      ? clinic.name_ar
      : clinic.name
    : "";

  return (
    <M3AppShell
      title={L(locale, "Clinic Settings & Policies", "إعدادات وسياسات العيادة")}
      activePath="/admin/settings"
    >
      <WorkspaceGuard requireClinic>
        <div className="grid min-w-0 gap-4">
          {error && (
            <M3SafetyBanner
              variant="warning"
              title={L(locale, "Could not load clinic settings", "تعذّر تحميل إعدادات العيادة")}
              description={error}
            />
          )}

          {loading ? (
            <M3StateView
              variant="loading"
              title={L(locale, "Loading clinic settings…", "جارٍ تحميل إعدادات العيادة…")}
            />
          ) : (
            clinic && (
              <>
                <M3Card
                  variant="outlined"
                  title={`${clinicDisplayName} · ${L(locale, "Appointment & Compliance Policies", "سياسات المواعيد والامتثال")}`}
                >
                  <p className="mb-4 text-body-sm text-on-surface-variant">
                    {L(
                      locale,
                      "Configure cancellation rules, emergency chart access duration, and medical record retention periods. All changes are automatically recorded in the audit log.",
                      "اضبط قواعد الإلغاء، ومدة الوصول الطارئ للملفات، وفترات حفظ السجلات الطبية والمالية. يتم توثيق جميع التغييرات تلقائيًا في سجل التدقيق.",
                    )}
                  </p>
                  <ClinicPolicyForm
                    clinic={clinic}
                    busy={busy}
                    onSave={async (payload) => {
                      setBusy(true);
                      setError(null);
                      try {
                        const updated = await apiRequest<ClinicDto>(
                          `/admin/clinics/${clinic.id}/settings`,
                          {
                            method: "PATCH",
                            body: payload,
                            ctx: headersRef.current(),
                            onTokenRefreshed: applyAuthRef.current,
                          },
                        );
                        setClinic(updated.data);
                        showToast(
                          L(locale, "Clinic policies saved", "تم حفظ سياسات العيادة بنجاح"),
                        );
                      } catch (err) {
                        const msg = humanizeApiError(err, locale).detail;
                        setError(msg);
                        showToast(msg);
                      } finally {
                        setBusy(false);
                      }
                    }}
                  />
                </M3Card>

                <M3Card
                  variant="outlined"
                  title={L(locale, "Patient Consent Templates", "نماذج موافقة المرضى")}
                  aside={<M3Badge tone="neutral">{templates.length}</M3Badge>}
                >
                  <div className="grid gap-4">
                    <p className="text-body-sm text-on-surface-variant">
                      {L(
                        locale,
                        "Manage bilingual English and Arabic privacy notices and telemedicine consent forms.",
                        "إدارة إشعارات الخصوصية ونماذج موافقة الاستشارات الطبية باللغتين العربية والإنجليزية.",
                      )}
                    </p>

                    <div className="grid gap-2.5">
                      {templates.map((tpl) => {
                        const primaryTitle =
                          locale === "ar" && tpl.title_ar ? tpl.title_ar : tpl.title;
                        const secondaryTitle =
                          locale === "ar" ? tpl.title : tpl.title_ar;
                        return (
                          <M3Row
                            key={tpl.id}
                            icon="verified_user"
                            title={`${primaryTitle} · ${formatConsentVersion(tpl.version)}`}
                            detail={`${consentTypeLabel(tpl.consent_type, locale)}${secondaryTitle ? ` · ${secondaryTitle}` : ""}`}
                            status={
                              <div className="flex flex-wrap items-center gap-1.5">
                                {tpl.is_mandatory && (
                                  <M3Badge tone="warning">
                                    {L(locale, "Required", "إلزامي")}
                                  </M3Badge>
                                )}
                                <M3Badge tone={tpl.is_active ? "success" : "neutral"}>
                                  {tpl.is_active
                                    ? L(locale, "Active", "نشط")
                                    : L(locale, "Archived", "مؤرشف")}
                                </M3Badge>
                              </div>
                            }
                          />
                        );
                      })}
                    </div>

                    <PublishConsentForm
                      busy={busy}
                      onPublish={async (payload) => {
                        setBusy(true);
                        setError(null);
                        try {
                          await apiRequest("/admin/consent-templates", {
                            method: "POST",
                            body: payload,
                            ctx: headersRef.current(),
                            onTokenRefreshed: applyAuthRef.current,
                          });
                          showToast(
                            L(
                              locale,
                              "New consent template published",
                              "تم نشر الإصدار الجديد من نموذج الموافقة",
                            ),
                          );
                          await loadAll();
                        } catch (err) {
                          const msg = humanizeApiError(err, locale).detail;
                          setError(msg);
                          showToast(msg);
                        } finally {
                          setBusy(false);
                        }
                      }}
                    />
                  </div>
                </M3Card>
              </>
            )
          )}
        </div>
      </WorkspaceGuard>
    </M3AppShell>
  );
}

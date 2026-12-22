"use client";

/**
 * SCR-004 Patient Consent Gate (/consent-gate) — Figma 63:1227/63:2128,
 * policy sheet 63:1800/63:2563, consent-saved sheet 63:1681/63:2468.
 * GET /consents/pending; sign each template POST /consents/records
 * {patient_id, consent_template_id, accepted:true}; then workspace home.
 */
import { useCallback, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import {
  M3BottomSheet, M3Button, M3Card, M3Checkbox, M3Chip, M3Icon,
  M3SafetyBanner, M3StateView,
} from "@/components/m3";
import {
  apiRequest, type ConsentTemplateDto,
} from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AuthHeading, M3AuthFrame } from "./M3AuthFrame";
import { L, errorMessage, pickString } from "./auth-api";

const POLICY_SECTIONS: Array<[string, string, string, string]> = [
  ["1. Telemedicine Care",
    "Video visits & digital prescriptions are provided by licensed clinicians. A video visit does not replace emergency care.",
    "1. الرعاية عن بُعد",
    "تُقدَّم الزيارات المرئية والوصفات الرقمية من ممارسين مرخصين. الزيارة المرئية لا تحل محل رعاية الطوارئ."],
  ["2. Health Data & PDPL",
    "Records are encrypted at rest, retained 10 years per MOH regulation, and accessible only to your care team.",
    "2. البيانات الصحية ونظام حماية البيانات",
    "السجلات مشفرة عند التخزين، وتُحفظ 10 سنوات وفق لوائح وزارة الصحة، ولا يصل إليها إلا فريق رعايتك."],
  ["3. Emergencies",
    "In an emergency call 997 immediately. Do not wait for an online clinician.",
    "3. الطوارئ",
    "في حالات الطوارئ اتصل بـ 997 فورًا. لا تنتظر طبيبًا عبر الإنترنت."],
];

export function templateTitle(t: ConsentTemplateDto, locale: "en" | "ar") {
  return pickString(
    t,
    locale === "ar" ? ["title_ar", "title", "name"] : ["title", "name"],
    L(locale, "Patient Terms & Privacy", "شروط المريض والخصوصية"),
  );
}

export function ConsentGateScreen() {
  const { locale } = useI18n();
  const auth = useAuth();
  const router = useRouter();
  const [templates, setTemplates] = useState<ConsentTemplateDto[] | null>(null);
  const [agreed, setAgreed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [policyOpen, setPolicyOpen] = useState(false);
  const [savedOpen, setSavedOpen] = useState(false);

  const load = useCallback(async () => {
    setError(null);
    try {
      const { data } = await apiRequest<{
        pending_templates: ConsentTemplateDto[];
      }>("/consents/pending", { ctx: auth.headersCtx() });
      setTemplates(data.pending_templates ?? []);
    } catch (err) {
      setError(errorMessage(err, locale));
      setTemplates([]);
    }
    // headersCtx identity changes with auth state; load once on mount.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [locale]);

  useEffect(() => { void load(); }, [load]);

  async function onAgree() {
    if (!templates?.length) return;
    setBusy(true); setError(null);
    try {
      const patientId = auth.activePatientProfileId ?? auth.user?.patient_id ?? "";
      for (const t of templates) {
        await apiRequest("/consents/records", {
          method: "POST", ctx: auth.headersCtx(),
          body: {
            patient_id: patientId,
            consent_template_id: t.id,
            accepted: true,
          },
        });
      }
      setSavedOpen(true);
    } catch (err) {
      setError(errorMessage(err, locale));
    } finally { setBusy(false); }
  }

  const version = templates?.[0]
    ? pickString(templates[0], ["version"], "v2.1") : "v2.1";

  return (
    <M3AuthFrame wide>
      <AuthHeading
        chip={<M3Chip variant="info" icon="shield">
          {`${version.startsWith("v") ? version : `v${version}`} · ${L(locale, "Dec 2026", "ديسمبر 2026")}`}
        </M3Chip>}
        title={L(locale, "Patient Consent", "موافقة المريض")}
        subtitle={L(locale,
          "Please review and accept the terms below to continue your care.",
          "يرجى مراجعة الشروط التالية وقبولها لمتابعة رعايتك.")}
      />
      {error && <M3SafetyBanner variant="critical" title={error} />}
      {templates === null ? (
        <M3StateView variant="loading"
          title={L(locale, "Loading consent…", "جارٍ تحميل الموافقة…")} />
      ) : templates.length === 0 && !error ? (
        <M3StateView
          variant="empty"
          title={L(locale, "You're all set", "كل شيء جاهز")}
          description={L(locale, "No pending consents.",
            "لا توجد موافقات معلّقة.")}
          actionLabel={L(locale, "Continue", "متابعة")}
          onAction={() =>
            router.push(auth.workspaceHomeForRole(auth.user?.role))}
        />
      ) : (
        <div className="flex flex-col gap-4">
          {templates.map((t) => (
            <M3Card key={t.id} variant="outlined" className="p-4">
              <div className="flex items-start gap-3">
                <span className="grid size-10 shrink-0 place-items-center rounded-m3-full bg-primary-container text-on-primary-container">
                  <M3Icon name="shield" size={22} />
                </span>
                <div className="min-w-0">
                  <h2 className="text-title-md text-on-surface">
                    {templateTitle(t, locale)}
                  </h2>
                  <p className="pt-1 text-body-md text-on-surface-variant">
                    {pickString(
                      t,
                      locale === "ar"
                        ? ["body_markdown_ar", "body_markdown", "body", "content", "description"]
                        : ["body_markdown", "body", "content", "description"],
                      L(locale,
                        "Telemedicine Care — Video visits & digital prescriptions. Visible only to your care team.",
                        "الرعاية عن بُعد — زيارات مرئية ووصفات رقمية. مرئية فقط لفريق رعايتك."),
                    )}
                  </p>
                </div>
              </div>
            </M3Card>
          ))}
          <M3SafetyBanner
            variant="warning" icon="warning"
            title={L(locale, "Emergencies", "الطوارئ")}
            description={L(locale,
              "In an emergency call 997 immediately — online care is not for emergencies.",
              "في الطوارئ اتصل بـ 997 فورًا — الرعاية عبر الإنترنت ليست للطوارئ.")}
          />
          <M3Checkbox
            checked={agreed} onChange={setAgreed}
            label={L(locale, "I agree to the Patient Terms",
              "أوافق على شروط المريض")}
          />
          <button type="button" onClick={() => setPolicyOpen(true)}
            className="flex items-center gap-1 self-start text-label-lg text-primary">
            {L(locale, "Read Full Policy", "قراءة السياسة كاملة")}
            <M3Icon name="chevron_right" size={18} />
          </button>
          <M3Button fullWidth loading={busy} disabled={!agreed}
            onClick={onAgree} trailingIcon="arrow_forward">
            {L(locale, "Agree & Continue", "أوافق ومتابعة")}
          </M3Button>
        </div>
      )}
      <M3BottomSheet
        open={policyOpen} onClose={() => setPolicyOpen(false)}
        title={L(locale, "Patient Terms & PDPL Privacy v2.1",
          "شروط المريض وخصوصية البيانات v2.1")}
      >
        <div className="flex max-h-[60dvh] flex-col gap-4 overflow-y-auto pb-2">
          {POLICY_SECTIONS.map(([enT, enB, arT, arB]) => (
            <section key={enT}>
              <h3 className="text-title-sm text-on-surface">
                {L(locale, enT, arT)}
              </h3>
              <p className="pt-1 text-body-md text-on-surface-variant">
                {L(locale, enB, arB)}
              </p>
            </section>
          ))}
          {templates?.map((t) => {
            const body = pickString(
              t,
              locale === "ar"
                ? ["body_markdown_ar", "body_markdown", "body", "content"]
                : ["body_markdown", "body", "content"],
            );
            return body ? (
              <section key={t.id}>
                <h3 className="text-title-sm text-on-surface">
                  {templateTitle(t, locale)}
                </h3>
                <p className="whitespace-pre-line pt-1 text-body-md text-on-surface-variant">
                  {body}
                </p>
              </section>
            ) : null;
          })}
          <M3Button fullWidth onClick={() => setPolicyOpen(false)}>
            {L(locale, "Done", "تم")}
          </M3Button>
        </div>
      </M3BottomSheet>
      <M3BottomSheet
        open={savedOpen} onClose={() => setSavedOpen(false)}
        title={L(locale, "Consent Saved", "تم حفظ الموافقة")}
      >
        <div className="flex flex-col items-center gap-3 pb-2 text-center">
          <span className="grid size-16 place-items-center rounded-m3-full bg-success-container text-on-success-container">
            <M3Icon name="check_circle" size={32} />
          </span>
          <p className="text-body-md text-on-surface-variant">
            {L(locale,
              "Your consent has been recorded. You can review or revoke it anytime from Account settings.",
              "تم تسجيل موافقتك. يمكنك مراجعتها أو إلغاؤها في أي وقت من إعدادات الحساب.")}
          </p>
          <M3Button fullWidth trailingIcon="arrow_forward"
            onClick={() => {
              setSavedOpen(false);
              router.push(auth.workspaceHomeForRole(auth.user?.role));
            }}>
            {L(locale, "Continue", "متابعة")}
          </M3Button>
        </div>
      </M3BottomSheet>
    </M3AuthFrame>
  );
}

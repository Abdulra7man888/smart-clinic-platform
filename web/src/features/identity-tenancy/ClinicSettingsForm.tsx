"use client";

import React, { useEffect, useState } from "react";
import { M3Button, M3Checkbox, M3Select, M3TextField } from "@/components/m3";
import { useI18n } from "@/lib/i18n";
import type { ClinicDto } from "./types";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

export function consentTypeLabel(consentType: string, locale: "en" | "ar"): string {
  const map: Record<string, [string, string]> = {
    Telemedicine: ["Telemedicine Consent", "موافقة الاستشارة عن بُعد"],
    PrivacyPolicy: ["Privacy Notice", "إشعار الخصوصية"],
    SessionRecording: ["Session Recording", "تسجيل الجلسة"],
    AIScribe: ["AI Visit Notes", "تدوين الملاحظات الذكي"],
    DataProcessing: ["Data Processing", "معالجة البيانات"],
    GuardianConsent: ["Guardian Consent", "موافقة ولي الأمر"],
  };
  const pair = map[consentType] ?? [consentType, consentType];
  return locale === "ar" ? pair[1] : pair[0];
}

export function formatConsentVersion(version: string): string {
  const trimmed = version.trim();
  if (!trimmed) return "v1.0";
  return /^v/i.test(trimmed) ? trimmed : `v${trimmed}`;
}

export function ClinicPolicyForm({
  clinic,
  onSave,
  busy,
}: {
  clinic: ClinicDto;
  onSave: (payload: Record<string, unknown>) => Promise<void>;
  busy: boolean;
}) {
  const { locale } = useI18n();
  const [freeWindow, setFreeWindow] = useState(String(clinic.cancellation_free_window_hours));
  const [graceMins, setGraceMins] = useState(String(clinic.no_show_grace_minutes));
  const [lateFee, setLateFee] = useState(String(clinic.late_cancel_fee_percent));
  const [bgTtl, setBgTtl] = useState(String(clinic.break_glass_ttl_minutes));
  const [clinicalYrs, setClinicalYrs] = useState(String(clinic.retention_years_clinical));
  const [financialYrs, setFinancialYrs] = useState(String(clinic.retention_years_financial));

  useEffect(() => {
    setFreeWindow(String(clinic.cancellation_free_window_hours));
    setGraceMins(String(clinic.no_show_grace_minutes));
    setLateFee(String(clinic.late_cancel_fee_percent));
    setBgTtl(String(clinic.break_glass_ttl_minutes));
    setClinicalYrs(String(clinic.retention_years_clinical));
    setFinancialYrs(String(clinic.retention_years_financial));
  }, [clinic]);

  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        await onSave({
          cancellation_free_window_hours: Number(freeWindow),
          no_show_grace_minutes: Number(graceMins),
          late_cancel_fee_percent: Number(lateFee),
          break_glass_ttl_minutes: Number(bgTtl),
          retention_years_clinical: Number(clinicalYrs),
          retention_years_financial: Number(financialYrs),
        });
      }}
      className="grid min-w-0 grid-cols-1 gap-3.5 @min-[560px]:grid-cols-2 @min-[900px]:grid-cols-3"
    >
      <M3TextField
        label={L(locale, "Free Cancellation Window (hours)", "فترة الإلغاء المجاني (ساعات)")}
        type="number"
        min={0}
        value={freeWindow}
        onChange={(e) => setFreeWindow(e.target.value)}
      />
      <M3TextField
        label={L(locale, "No-Show Grace Period (minutes)", "مهلة التأخر عن الموعد (دقائق)")}
        type="number"
        min={0}
        value={graceMins}
        onChange={(e) => setGraceMins(e.target.value)}
      />
      <M3TextField
        label={L(locale, "Late Cancellation Fee (%)", "رسوم الإلغاء المتأخر (%)")}
        type="number"
        min={0}
        max={100}
        value={lateFee}
        onChange={(e) => setLateFee(e.target.value)}
      />
      <M3TextField
        label={L(locale, "Emergency Access Duration (15–60 min)", "مدة الوصول الطارئ (١٥–٦٠ دقيقة)")}
        type="number"
        min={15}
        max={60}
        value={bgTtl}
        onChange={(e) => setBgTtl(e.target.value)}
      />
      <M3TextField
        label={L(locale, "Medical Record Retention (years, min 5)", "حفظ السجلات الطبية (سنوات، بحد أدنى ٥)")}
        type="number"
        min={5}
        value={clinicalYrs}
        onChange={(e) => setClinicalYrs(e.target.value)}
      />
      <M3TextField
        label={L(locale, "Financial Record Retention (years, min 5)", "حفظ السجلات المالية (سنوات، بحد أدنى ٥)")}
        type="number"
        min={5}
        value={financialYrs}
        onChange={(e) => setFinancialYrs(e.target.value)}
      />
      <div className="col-span-full pt-1">
        <M3Button type="submit" variant="filled" icon="check_circle" disabled={busy}>
          {busy
            ? L(locale, "Saving…", "جارٍ الحفظ…")
            : L(locale, "Save Clinic Policies", "حفظ سياسات العيادة")}
        </M3Button>
      </div>
    </form>
  );
}

export function PublishConsentForm({
  onPublish,
  busy,
}: {
  onPublish: (payload: {
    consent_type: string;
    version: string;
    title: string;
    title_ar: string;
    body_markdown: string;
    body_markdown_ar: string;
    is_mandatory: boolean;
  }) => Promise<void>;
  busy: boolean;
}) {
  const { locale } = useI18n();
  const [consentType, setConsentType] = useState("Telemedicine");
  const [version, setVersion] = useState("v2.0");
  const [title, setTitle] = useState("");
  const [titleAr, setTitleAr] = useState("");
  const [body, setBody] = useState("");
  const [bodyAr, setBodyAr] = useState("");
  const [isMandatory, setIsMandatory] = useState(true);

  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        await onPublish({
          consent_type: consentType,
          version: version.trim(),
          title: title.trim(),
          title_ar: titleAr.trim(),
          body_markdown: body.trim(),
          body_markdown_ar: bodyAr.trim(),
          is_mandatory: isMandatory,
        });
        setTitle("");
        setTitleAr("");
        setBody("");
        setBodyAr("");
      }}
      className="grid min-w-0 grid-cols-1 gap-3.5 border-t border-outline-variant pt-4"
    >
      <p className="text-title-sm font-medium text-on-surface">
        {L(locale, "Publish New Consent Version", "نشر إصدار جديد من نموذج الموافقة")}
      </p>
      <div className="grid min-w-0 grid-cols-1 gap-3 @min-[560px]:grid-cols-2">
        <M3Select
          label={L(locale, "Consent Category", "نوع الموافقة")}
          value={consentType}
          onChange={(e) => setConsentType(e.target.value)}
        >
          {(
            [
              "Telemedicine",
              "PrivacyPolicy",
              "SessionRecording",
              "AIScribe",
              "DataProcessing",
              "GuardianConsent",
            ] as const
          ).map((ct) => (
            <option key={ct} value={ct}>
              {consentTypeLabel(ct, locale)}
            </option>
          ))}
        </M3Select>
        <M3TextField
          label={L(locale, "Version", "رقم الإصدار")}
          value={version}
          onChange={(e) => setVersion(e.target.value)}
          placeholder="v2.0"
          required
        />
        <M3TextField
          label={L(locale, "Title (English)", "العنوان (بالإنجليزية)")}
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          required
        />
        <M3TextField
          label={L(locale, "Title (Arabic)", "العنوان (بالعربية)")}
          value={titleAr}
          onChange={(e) => setTitleAr(e.target.value)}
          dir="rtl"
          required
        />
      </div>

      <label className="flex min-w-0 flex-col gap-1.5">
        <span className="text-label-md text-on-surface-variant">
          {L(locale, "Consent Text (English)", "نص الموافقة (بالإنجليزية)")}
        </span>
        <textarea
          className="min-h-[84px] w-full rounded-m3-md border border-outline bg-surface-container-lowest px-3.5 py-2.5 text-body-md text-on-surface outline-none focus:border-primary focus:ring-1 focus:ring-primary"
          rows={3}
          value={body}
          onChange={(e) => setBody(e.target.value)}
          required
        />
      </label>

      <label className="flex min-w-0 flex-col gap-1.5">
        <span className="text-label-md text-on-surface-variant">
          {L(locale, "Consent Text (Arabic)", "نص الموافقة (بالعربية)")}
        </span>
        <textarea
          className="min-h-[84px] w-full rounded-m3-md border border-outline bg-surface-container-lowest px-3.5 py-2.5 text-body-md text-on-surface outline-none focus:border-primary focus:ring-1 focus:ring-primary"
          rows={3}
          dir="rtl"
          value={bodyAr}
          onChange={(e) => setBodyAr(e.target.value)}
          required
        />
      </label>

      <M3Checkbox
        checked={isMandatory}
        onChange={setIsMandatory}
        label={L(
          locale,
          "Required before booking or telehealth visits (patients must review and accept)",
          "إلزامي قبل الحجز أو الاستشارات (يجب على المريض مراجعته والموافقة عليه)",
        )}
      />

      <div>
        <M3Button type="submit" variant="tonal" icon="add" disabled={busy}>
          {busy
            ? L(locale, "Publishing…", "جارٍ النشر…")
            : L(locale, "Publish Consent Version", "نشر إصدار الموافقة")}
        </M3Button>
      </div>
    </form>
  );
}

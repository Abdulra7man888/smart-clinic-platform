"use client";
/** SCR-026 Health Profile & Medical Baseline (Figma 67:4067 / 66:3674). */
import { useEffect, useState } from "react";
import {
  M3Button, M3Card, M3Chip, M3SafetyBanner, M3Select, M3TextField,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { errorMessage } from "@/features/auth/auth-api";
import type { PatientProfileDto } from "@/features/identity-tenancy/types";
import { L, LoadingOrError, initials, pickStr, useLoad } from "./patient-shared";

const BLOOD = ["O+", "O-", "A+", "A-", "B+", "B-", "AB+", "AB-"];
export function profileName(p: PatientProfileDto | undefined, locale: string): string {
  if (!p) return "—";
  return (locale === "ar" ? p.full_name_ar : undefined)
    ?? ([p.first_name, p.last_name].filter(Boolean).join(" ") || "—");
}
export function HealthProfileScreen({ initialProfile }: {
  initialProfile?: PatientProfileDto;
}) {
  const auth = useAuth(); const { locale } = useI18n();
  const targetPatientId = auth.activePatientProfileId ?? auth.user?.patient_id;
  const [etag, setEtag] = useState<string | null>(null);
  const { data, error, loading, reload } = useLoad<PatientProfileDto | undefined>(async () => {
    if (!targetPatientId) return undefined;
    const res = await apiRequest<PatientProfileDto>(
      `/patients/${targetPatientId}`,
      { ctx: auth.headersCtx(), onTokenRefreshed: auth.applyAuthResponse },
    );
    setEtag(res.etag ?? null);
    return res.data;
  }, [targetPatientId], initialProfile);
  const [form, setForm] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  useEffect(() => {
    if (!data) return;
    const join = (v: unknown) =>
      Array.isArray(v)
        ? v.map((item) => (typeof item === "string" ? item : pickStr(item, ["name", "label", "title"]) ?? JSON.stringify(item))).join(", ")
        : String(v ?? "");
    setForm({
      blood_type: data.blood_type ?? "", address: data.address ?? "",
      emergency_contact_name: data.emergency_contact_name ?? "",
      emergency_contact_phone: data.emergency_contact_phone ?? "",
      emergency_contact_relation: data.emergency_contact_relation ?? "",
      preferred_pharmacy: data.preferred_pharmacy_name ?? "",
      chronic_conditions: join(data.chronic_conditions),
      surgical_history: join(data.surgical_history),
      family_history: join(data.family_history),
      immunizations: join(data.immunizations),
    });
  }, [data]);
  const set = (k: string, v: string) => setForm((f) => ({ ...f, [k]: v }));
  async function save() {
    if (!targetPatientId) return;
    setBusy(true); setSaveError(null); setNotice(null);
    const splitObjs = (s: string) =>
      s.split(",").map((x) => x.trim()).filter(Boolean).map((name) => ({ name }));
    try {
      await apiRequest(`/patients/${targetPatientId}`, {
        method: "PATCH",
        ctx: auth.headersCtx({ ifMatch: etag ?? undefined }),
        onTokenRefreshed: auth.applyAuthResponse,
        body: {
          blood_type: form.blood_type || null,
          address: form.address || null,
          emergency_contact_name: form.emergency_contact_name || null,
          emergency_contact_phone: form.emergency_contact_phone || null,
          emergency_contact_relation: form.emergency_contact_relation || null,
          preferred_pharmacy_name: form.preferred_pharmacy || null,
          chronic_conditions: splitObjs(form.chronic_conditions ?? ""),
          surgical_history: splitObjs(form.surgical_history ?? ""),
          family_history: splitObjs(form.family_history ?? ""),
          immunizations: splitObjs(form.immunizations ?? ""),
        },
      });
      setNotice(L(locale, "Health profile saved.", "تم حفظ الملف الصحي."));
      await reload();
    } catch (e) { setSaveError(errorMessage(e, locale)); }
    finally { setBusy(false); }
  }
  const rawAllergies = (data as unknown as { allergies?: Array<string | { name?: string; allergen?: string; severity?: string }> } | undefined)?.allergies ?? [];
  const allergies = rawAllergies.map((a) =>
    typeof a === "string" ? a : [a.name ?? a.allergen, a.severity].filter(Boolean).join(" · "));
  const field = (key: string, en: string, ar: string) => (
    <M3TextField key={key} label={L(locale, en, ar)} value={form[key] ?? ""}
      onChange={(e) => set(key, e.target.value)} />
  );
  return (
    <div className="flex flex-col gap-4">
      <LoadingOrError loading={loading && !data} error={error} onRetry={() => void reload()} />
      {data && (
        <>
          <M3Card variant="elevated" className="p-5">
            <div className="flex flex-wrap items-center gap-4">
              <div aria-hidden className="flex size-16 items-center justify-center rounded-m3-full bg-primary-container text-title-lg text-on-primary-container">
                {initials(profileName(data, locale))}</div>
              <div className="min-w-0 flex-1">
                <h1 className="text-headline-sm text-on-surface">{profileName(data, locale)}</h1>
                <p className="text-body-md text-on-surface-variant">
                  {[data.date_of_birth, data.biological_sex,
                    data.blood_type && `${L(locale, "Blood", "فصيلة الدم")} ${data.blood_type}`]
                    .filter(Boolean).join(" · ")}</p>
              </div>
              <M3Chip variant="success" icon="verified">
                {L(locale, "Verified", "موثّق")}</M3Chip>
            </div>
          </M3Card>
          {allergies.length > 0 && (
            <M3SafetyBanner variant="critical"
              title={L(locale, "Allergies", "الحساسية")}
              description={allergies.join(" · ")} />)}
          <M3Card variant="outlined" className="flex flex-col gap-4 p-5">
            <h2 className="text-title-md text-on-surface">
              {L(locale, "Medical baseline", "البيانات الطبية الأساسية")}</h2>
            <div className="grid gap-3 @min-[640px]:grid-cols-2">
              <M3Select label={L(locale, "Blood type", "فصيلة الدم")}
                value={form.blood_type ?? ""} onChange={(e) => set("blood_type", e.target.value)}>
                <option value="">{L(locale, "Select", "اختر")}</option>
                {BLOOD.map((b) => <option key={b} value={b}>{b}</option>)}
              </M3Select>
              {field("preferred_pharmacy", "Preferred pharmacy", "الصيدلية المفضلة")}
              {field("address", "Address", "العنوان")}
              {field("chronic_conditions", "Chronic conditions (comma-separated)", "الأمراض المزمنة")}
              {field("surgical_history", "Surgical history", "التاريخ الجراحي")}
              {field("family_history", "Family history", "التاريخ العائلي")}
              {field("immunizations", "Immunizations (comma-separated)", "التطعيمات")}
            </div>
            <h2 className="text-title-md text-on-surface">
              {L(locale, "Emergency contact", "جهة اتصال الطوارئ")}</h2>
            <div className="grid gap-3 @min-[640px]:grid-cols-3">
              {field("emergency_contact_name", "Name", "الاسم")}
              {field("emergency_contact_phone", "Phone", "الهاتف")}
              {field("emergency_contact_relation", "Relation", "العلاقة")}
            </div>
            {pickStr(data, ["consent_status"]) && (
              <p className="text-body-md text-on-surface-variant">
                {L(locale, "Consent", "الموافقة")}: {pickStr(data, ["consent_status"])}</p>)}
            {notice && <p role="status" className="text-body-md text-success">{notice}</p>}
            {saveError && <p role="alert" className="text-body-md text-error">{saveError}</p>}
            <M3Button loading={busy} onClick={() => void save()}>
              {L(locale, "Save Profile", "حفظ الملف")}</M3Button>
          </M3Card>
        </>
      )}
    </div>
  );
}
export default HealthProfileScreen;

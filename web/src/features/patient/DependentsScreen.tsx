"use client";
/** SCR-027 Family & Dependents (Figma 67:4194 / 66:3779) + Create/Edit sheet. */
import { useState } from "react";
import {
  M3ActionMenu, M3BottomSheet, M3Button, M3Card, M3Checkbox, M3Chip, M3Select, M3TextField,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import type { PatientProfileDto } from "@/features/identity-tenancy/types";
import { L, LoadingOrError, initials, useLoad } from "./patient-shared";
import { profileName } from "./HealthProfileScreen";

const EMPTY_FORM = {
  first_name: "",
  last_name: "",
  full_name_ar: "",
  date_of_birth: "",
  biological_sex: "Female",
  guardian_relationship: "",
  nationality_code: "SA",
  blood_type: "",
};

export function DependentsScreen({ initialDependents }: {
  initialDependents?: PatientProfileDto[];
}) {
  const auth = useAuth();
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { data, error, loading, reload } = useLoad<PatientProfileDto[]>(async () => {
    const { data: res } = await apiRequest<{ data: PatientProfileDto[] }>(
      "/patients/me/dependents",
      { ctx: auth.headersCtx(), onTokenRefreshed: auth.applyAuthResponse },
    );
    return res.data ?? [];
  }, [], initialDependents);

  const [sheetOpen, setSheetOpen] = useState(false);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [consent, setConsent] = useState(false);
  const [form, setForm] = useState(EMPTY_FORM);

  const set = (k: keyof typeof EMPTY_FORM, v: string) => setForm((f) => ({ ...f, [k]: v }));
  const viewingSelf =
    !auth.activePatientProfileId || auth.activePatientProfileId === auth.user?.patient_id;

  function openCreate() {
    setEditingId(null);
    setForm(EMPTY_FORM);
    setConsent(false);
    setFormError(null);
    setSheetOpen(true);
  }

  function openEdit(dep: PatientProfileDto) {
    setEditingId(dep.id);
    setForm({
      first_name: dep.first_name ?? "",
      last_name: dep.last_name ?? "",
      full_name_ar: dep.full_name_ar ?? "",
      date_of_birth: dep.date_of_birth ?? "",
      biological_sex: dep.biological_sex ?? "Female",
      guardian_relationship: dep.guardian_relationship ?? "",
      nationality_code: dep.nationality_code ?? "SA",
      blood_type: dep.blood_type ?? "",
    });
    setConsent(true);
    setFormError(null);
    setSheetOpen(true);
  }

  async function save() {
    setBusy(true);
    setFormError(null);
    try {
      if (editingId) {
        await apiRequest(`/patients/${editingId}`, {
          method: "PATCH",
          ctx: auth.headersCtx(),
          onTokenRefreshed: auth.applyAuthResponse,
          body: {
            full_name_ar: form.full_name_ar || null,
            blood_type: form.blood_type || null,
            date_of_birth: form.date_of_birth || null,
            biological_sex: form.biological_sex || null,
          },
        });
        showToast(L(locale, "Family member updated", "تم تحديث بيانات فرد العائلة"));
      } else {
        await apiRequest("/patients/me/dependents", {
          method: "POST",
          ctx: auth.headersCtx(),
          onTokenRefreshed: auth.applyAuthResponse,
          body: {
            ...form,
            full_name_ar: form.full_name_ar || null,
            blood_type: form.blood_type || null,
          },
        });
        showToast(L(locale, "Family member added", "تمت إضافة فرد العائلة"));
      }
      setSheetOpen(false);
      await reload();
    } catch (e) {
      setFormError(humanizeApiError(e, locale).detail);
    } finally {
      setBusy(false);
    }
  }

  const row = (p: PatientProfileDto | null, isSelf: boolean) => {
    const id = isSelf ? null : p!.id;
    const active = isSelf ? viewingSelf : auth.activePatientProfileId === p!.id;
    const name = isSelf
      ? locale === "ar" && auth.user?.full_name_ar
        ? auth.user.full_name_ar
        : auth.user?.full_name
      : profileName(p!, locale);
    return (
      <M3Card key={id ?? "self"} variant={active ? "elevated" : "outlined"} className="grid gap-3 p-4">
        <div className="flex items-center gap-3">
          <div
            aria-hidden
            className="flex size-12 shrink-0 items-center justify-center rounded-m3-full bg-secondary-container text-title-sm text-on-secondary-container"
          >
            {initials(name)}
          </div>
          <div className="min-w-0 flex-1">
            <h2 className="truncate text-title-md text-on-surface">
              {name}
              {isSelf && ` (${L(locale, "Me", "أنا")})`}
            </h2>
            <p className="text-body-sm text-on-surface-variant">
              {[p?.guardian_relationship, p?.date_of_birth, p?.blood_type]
                .filter(Boolean)
                .join(" · ") || L(locale, "Primary account holder", "صاحب الحساب الرئيسي")}
            </p>
          </div>
          <div className="flex shrink-0 items-center gap-1">
            {active && (
              <M3Chip variant="success" icon="check_circle">
                {L(locale, "Active", "نشط")}
              </M3Chip>
            )}
            {!isSelf && p && (
              <M3ActionMenu
                ariaLabel={L(locale, `Actions for ${name}`, `إجراءات ${name}`)}
                items={[
                  {
                    id: "edit",
                    label: L(locale, "Edit Details", "تعديل البيانات"),
                    icon: "edit",
                    onClick: () => openEdit(p),
                  },
                ]}
              />
            )}
          </div>
        </div>
        {!active && (
          <div className="flex flex-wrap justify-end gap-2 border-t border-outline-variant/60 pt-3">
            <M3Button
              variant="tonal"
              onClick={() => {
                auth.setActivePatientProfileId(id);
                showToast(
                  L(
                    locale,
                    `Switched active profile to ${name ?? "profile"}`,
                    `تم التبديل إلى ملف ${name ?? ""}`,
                  ),
                );
              }}
            >
              {L(locale, "Switch", "تبديل")}
            </M3Button>
          </div>
        )}
      </M3Card>
    );
  };

  return (
    <div className="flex flex-col gap-4">
      <M3Card variant="filled" className="p-4">
        <p className="text-body-md text-on-surface">
          {viewingSelf
            ? L(locale, "Viewing your own profile.", "تعرض ملفك الشخصي.")
            : L(
                locale,
                "Viewing as a family member. Bookings and records apply to them.",
                "تعرض كأحد أفراد العائلة. تنطبق الحجوزات والسجلات عليه.",
              )}
        </p>
      </M3Card>
      <LoadingOrError loading={loading && !data} error={error} onRetry={() => void reload()} />
      <div className="grid gap-3 @min-[768px]:grid-cols-2">
        {row(null, true)}
        {data?.map((p) => row(p, false))}
      </div>
      <div>
        <M3Button icon="person_add" onClick={openCreate}>
          {L(locale, "Add Family Member", "إضافة فرد من العائلة")}
        </M3Button>
      </div>
      <M3BottomSheet
        open={sheetOpen}
        onClose={() => setSheetOpen(false)}
        title={
          editingId
            ? L(locale, "Edit Family Member", "تعديل بيانات فرد العائلة")
            : L(locale, "Add Family Member", "إضافة فرد من العائلة")
        }
      >
        <div className="flex flex-col gap-3">
          {!editingId && (
            <div className="grid grid-cols-1 gap-3 @min-[380px]:grid-cols-2">
              <M3TextField
                label={L(locale, "First name", "الاسم الأول")}
                value={form.first_name}
                onChange={(e) => set("first_name", e.target.value)}
              />
              <M3TextField
                label={L(locale, "Last name", "اسم العائلة")}
                value={form.last_name}
                onChange={(e) => set("last_name", e.target.value)}
              />
            </div>
          )}
          <M3TextField
            label={L(locale, "Full name (Arabic)", "الاسم الكامل بالعربية")}
            value={form.full_name_ar}
            onChange={(e) => set("full_name_ar", e.target.value)}
          />
          <div className="grid grid-cols-1 gap-3 @min-[380px]:grid-cols-2">
            <M3TextField
              label={L(locale, "Date of birth", "تاريخ الميلاد")}
              type="date"
              value={form.date_of_birth}
              onChange={(e) => set("date_of_birth", e.target.value)}
            />
            <M3Select
              label={L(locale, "Biological sex", "الجنس البيولوجي")}
              value={form.biological_sex}
              onChange={(e) => set("biological_sex", e.target.value)}
            >
              <option value="Female">{L(locale, "Female", "أنثى")}</option>
              <option value="Male">{L(locale, "Male", "ذكر")}</option>
            </M3Select>
            {!editingId && (
              <>
                <M3TextField
                  label={L(locale, "Relationship", "العلاقة")}
                  value={form.guardian_relationship}
                  onChange={(e) => set("guardian_relationship", e.target.value)}
                  placeholder={L(locale, "e.g. Daughter", "مثال: ابنة")}
                />
                <M3TextField
                  label={L(locale, "Nationality code", "رمز الجنسية")}
                  value={form.nationality_code}
                  onChange={(e) => set("nationality_code", e.target.value)}
                />
              </>
            )}
            <M3Select
              label={L(locale, "Blood type", "فصيلة الدم")}
              value={form.blood_type}
              onChange={(e) => set("blood_type", e.target.value)}
            >
              <option value="">{L(locale, "Unknown", "غير معروف")}</option>
              {["O+", "O-", "A+", "A-", "B+", "B-", "AB+", "AB-"].map((b) => (
                <option key={b} value={b}>{b}</option>
              ))}
            </M3Select>
          </div>
          {!editingId && (
            <M3Checkbox
              checked={consent}
              onChange={setConsent}
              label={L(locale, "Guardian consent confirmed", "تم تأكيد موافقة ولي الأمر")}
            />
          )}
          {formError && <p role="alert" className="text-body-md text-error">{formError}</p>}
          <div className="flex gap-3">
            <M3Button variant="outlined" fullWidth onClick={() => setSheetOpen(false)}>
              {L(locale, "Cancel", "إلغاء")}
            </M3Button>
            <M3Button
              fullWidth
              loading={busy}
              disabled={!editingId && (!consent || !form.first_name || !form.date_of_birth)}
              onClick={() => void save()}
            >
              {L(locale, "Save", "حفظ")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>
    </div>
  );
}
export default DependentsScreen;

"use client";

/**
 * SCR-008 Account Settings, MFA, Sessions & Consents (/account) — Figma
 * 63:1507/63:2332; sessions sheet 63:1746, notification sheet 63:1767,
 * delete dialog 63:1657 (dark mirrors +763). GET /users/me,
 * GET /users/me/sessions, GET /consents/records (patients);
 * PATCH /users/me profile/localization/notification_preferences.
 * M3AppShell when signed in; M3StateView when unauthenticated.
 */
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useRouter } from "next/navigation";
import {
  M3AppShell, M3BottomSheet, M3Button, M3Card, M3Dialog, M3Icon,
  M3SafetyBanner, M3SegmentedButton, M3StateView, M3Switch,
  M3TextField, type M3IconName,
} from "@/components/m3";
import {
  apiRequest, type ConsentRecordDto, type UserProfileDto,
  type UserSessionDto,
} from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { useTheme } from "@/lib/theme";

type ThemePreference = "Light" | "Dark" | "System";
import { L, errorMessage, pickString } from "@/features/auth/auth-api";
import { MfaSecurityCard } from "./MfaSecurityCard";
import { ConsentsCard, SessionsCard } from "./SessionsAndConsentsCards";

const NOTIF_CHANNELS: Array<[string, string, string, string]> = [
  ["push", "Push Notifications", "إشعارات فورية", "Visit reminders & lab alerts"],
  ["sms", "SMS Alerts (24h & 15m)", "تنبيهات SMS", "Text reminders before visits"],
  ["whatsapp", "WhatsApp", "واتساب", "Messages via WhatsApp"],
  ["email", "Email Receipts & Summaries", "إيصالات وملخصات البريد", "Receipts after each visit"],
];

function Row({
  icon, title, value, onClick, danger,
}: {
  icon: M3IconName; title: string; value?: string;
  onClick?: () => void; danger?: boolean;
}) {
  return (
    <button type="button" onClick={onClick}
      className="flex min-h-14 w-full items-center gap-3 px-4 py-2 text-start">
      <M3Icon name={icon} size={24}
        className={danger ? "text-error" : "text-on-surface-variant"} />
      <span className={`flex-1 text-title-sm font-medium ${danger ? "text-error" : "text-on-surface"}`}>
        {title}
      </span>
      {value && (
        <span className="text-body-sm text-on-surface-variant">{value}</span>
      )}
      <M3Icon name="chevron_right" size={20}
        className="text-on-surface-variant" />
    </button>
  );
}

function initials(name: string): string {
  return name.split(/\s+/).filter(Boolean).slice(0, 2)
    .map((w) => w[0]?.toUpperCase()).join("") || "—";
}

export function AccountScreen() {
  const { locale, setLocale } = useI18n();
  const { preference, setPreference } = useTheme();
  const auth = useAuth();
  const router = useRouter();
  const [me, setMe] = useState<UserProfileDto | null>(null);
  const [sessions, setSessions] = useState<UserSessionDto[]>([]);
  const [consents, setConsents] = useState<ConsentRecordDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [fullName, setFullName] = useState("");
  const [fullNameAr, setFullNameAr] = useState("");
  const [notifOpen, setNotifOpen] = useState(false);
  const [notif, setNotif] = useState<Record<string, boolean>>({
    push: true, sms: true, whatsapp: false, email: true,
  });
  const [deleteOpen, setDeleteOpen] = useState(false);

  const load = useCallback(async () => {
    if (auth.isHydrating || !auth.user) { setLoading(auth.isHydrating); return; }
    setLoading(true); setError(null);
    try {
      const [{ data: profile }, { data: sessionData }] = await Promise.all([
        apiRequest<UserProfileDto>("/users/me", { ctx: auth.headersCtx(), onTokenRefreshed: auth.applyAuthResponse }),
        apiRequest<{ data: UserSessionDto[] }>("/users/me/sessions",
          { ctx: auth.headersCtx(), onTokenRefreshed: auth.applyAuthResponse }),
      ]);
      setMe(profile);
      setFullName(profile.full_name ?? "");
      setFullNameAr(profile.full_name_ar ?? "");
      if (profile.notification_preferences) {
        setNotif((prev) => ({ ...prev, ...profile.notification_preferences }));
      }
      setSessions(sessionData.data ?? []);
      const patientId = pickString(profile, ["patient_id"]);
      if (patientId) {
        const { data } = await apiRequest<{ data: ConsentRecordDto[] }>(
          "/consents/records", { ctx: auth.headersCtx(), onTokenRefreshed: auth.applyAuthResponse });
        setConsents(data.data ?? []);
      }
    } catch (err) {
      setError(errorMessage(err, locale));
      setMe(auth.user);
      setFullName(auth.user.full_name);
      setFullNameAr(auth.user.full_name_ar ?? "");
    } finally { setLoading(false); }
    // Load once per signed-in user / token.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [auth.isHydrating, auth.user?.id, auth.accessToken, locale]);

  useEffect(() => { void load(); }, [load]);
  useEffect(() => {
    if (typeof window !== "undefined" && new URLSearchParams(window.location.search).get("sheet") === "notifications") {
      setNotifOpen(true);
    }
  }, []);

  if (!auth.isHydrating && !auth.user) {
    return (
      <main className="min-h-dvh bg-surface">
        <M3StateView
          variant="error" className="mx-auto max-w-[560px] pt-16"
          title={L(locale, "Sign in to view your account",
            "سجّل الدخول لعرض حسابك")}
          description={L(locale,
            "Account settings, sessions and consents are available after sign-in.",
            "إعدادات الحساب والجلسات والموافقات متاحة بعد تسجيل الدخول.")}
          actionLabel={L(locale, "Sign In", "تسجيل الدخول")}
          onAction={() => router.push("/login")}
        />
      </main>
    );
  }

  const validAr = me?.full_name_ar && !/\?{2,}|^\?+$|\uFFFD/.test(me.full_name_ar.trim())
    ? me.full_name_ar.trim()
    : undefined;
  const displayName = locale === "ar"
    ? (validAr || me?.full_name || "") : (me?.full_name ?? "");

  async function patchMe(body: Record<string, unknown>) {
    await apiRequest("/users/me", {
      method: "PATCH", ctx: auth.headersCtx(), body,
    });
  }

  async function onSaveProfile() {
    setBusy(true); setError(null); setSaved(false);
    try {
      await patchMe({
        full_name: fullName, full_name_ar: fullNameAr || null,
        preferred_locale: locale, theme_preference: preference,
      });
      setSaved(true);
    } catch (err) {
      setError(errorMessage(err, locale));
    } finally { setBusy(false); }
  }

  function exportData() {
    const blob = new Blob(
      [JSON.stringify({ profile: me, sessions, consents }, null, 2)],
      { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url; a.download = "al-shifa-my-data.json"; a.click();
    URL.revokeObjectURL(url);
  }

  const content: ReactNode = (
    <div className="mx-auto flex w-full max-w-[720px] flex-col gap-4 px-5 py-6">
      <h1 className="text-headline-md text-on-surface">
        {L(locale, "Account", "الحساب")}
      </h1>
      {error && <M3SafetyBanner variant="critical" title={error} />}
      {saved && (
        <M3SafetyBanner variant="success"
          title={L(locale, "Profile saved", "تم حفظ الملف الشخصي")} />
      )}
      {loading ? (
        <M3StateView variant="loading"
          title={L(locale, "Loading account…", "جارٍ تحميل الحساب…")} />
      ) : (
        <>
          <M3Card variant="outlined" className="p-4">
            <div className="flex items-center gap-4">
              {me?.avatar_url ? (
                // eslint-disable-next-line @next/next/no-img-element
                <img src={me.avatar_url} alt="" className="size-16 rounded-m3-full object-cover" />
              ) : (
                <span className="grid size-16 place-items-center rounded-m3-full bg-primary-container text-headline-sm text-on-primary-container">
                  {initials(displayName)}
                </span>
              )}
              <div className="min-w-0">
                <p className="text-title-lg text-on-surface">{displayName}</p>
                <p className="truncate text-body-md text-on-surface-variant">
                  {me?.email ?? me?.phone ?? ""}
                </p>
                <p className="text-body-sm text-on-surface-variant">
                  {me?.role}
                </p>
              </div>
            </div>
            <div className="flex flex-col gap-4 pt-5">
              <M3TextField
                label={L(locale, "Full Name", "الاسم الكامل")}
                leadingIcon="person" value={fullName}
                onChange={(e) => setFullName(e.target.value)} />
              <M3TextField
                label={L(locale, "Full Name (Arabic)", "الاسم الكامل بالعربية")}
                leadingIcon="person" value={fullNameAr}
                onChange={(e) => setFullNameAr(e.target.value)} />
              <div>
                <p className="pb-2 text-label-lg text-on-surface-variant">
                  {L(locale, "Language", "اللغة")}
                </p>
                <M3SegmentedButton
                  ariaLabel={L(locale, "Language", "اللغة")}
                  value={locale}
                  onChange={(v) => setLocale(v as "en" | "ar")}
                  segments={[
                    { value: "en", label: "English" },
                    { value: "ar", label: "العربية" },
                  ]} />
              </div>
              <div>
                <p className="pb-2 text-label-lg text-on-surface-variant">
                  {L(locale, "Appearance", "المظهر")}
                </p>
                <M3SegmentedButton
                  ariaLabel={L(locale, "Appearance", "المظهر")}
                  value={preference}
                  onChange={(v) => setPreference(v as ThemePreference)}
                  segments={[
                    { value: "Light", label: L(locale, "Light", "فاتح") },
                    { value: "Dark", label: L(locale, "Dark", "داكن") },
                    { value: "System", label: L(locale, "System", "النظام") },
                  ]} />
              </div>
              <M3Button fullWidth loading={busy} onClick={onSaveProfile}>
                {L(locale, "Save Profile", "حفظ الملف الشخصي")}
              </M3Button>
            </div>
          </M3Card>

          <MfaSecurityCard mfaEnabled={me?.mfa_enabled} onChanged={load} />
          <SessionsCard sessions={sessions} onChanged={load} />
          {consents.length > 0 && (
            <ConsentsCard records={consents} onChanged={load} />
          )}

          <M3Card variant="outlined" className="divide-y divide-outline-variant py-1">
            <Row icon="language" title={L(locale, "Language", "اللغة")}
              value={locale === "ar" ? "العربية" : "English"}
              onClick={() => setLocale(locale === "ar" ? "en" : "ar")} />
            <Row icon="dark_mode" title={L(locale, "Appearance", "المظهر")}
              value={preference}
              onClick={() =>
                setPreference(preference === "Dark" ? "Light" : "Dark")} />
            <Row icon="notifications"
              title={L(locale, "Notifications", "الإشعارات")}
              value={L(locale, "Push & SMS", "فورية وSMS")}
              onClick={() => setNotifOpen(true)} />
            <Row icon="download" title={L(locale, "Export My Data", "تصدير بياناتي")}
              onClick={exportData} />
            <Row icon="delete" danger
              title={L(locale, "Delete Account", "حذف الحساب")}
              onClick={() => setDeleteOpen(true)} />
          </M3Card>

          <M3Button variant="outlined" fullWidth icon="arrow_back"
            onClick={async () => {
              await auth.logout();
              router.push("/login");
            }}>
            {L(locale, "Sign Out", "تسجيل الخروج")}
          </M3Button>
        </>
      )}

      <M3BottomSheet
        open={notifOpen} onClose={() => setNotifOpen(false)}
        title={L(locale, "Notification Preferences", "تفضيلات الإشعارات")}
      >
        <div className="flex flex-col gap-1 pb-2">
          <p className="pb-2 text-body-md text-on-surface-variant">
            {L(locale,
              "Choose how Al-Shifa sends visit reminders & lab alerts.",
              "اختر كيف ترسل الشفاء تذكيرات الزيارات وتنبيهات المختبر.")}
          </p>
          {NOTIF_CHANNELS.map(([key, en, ar, hint]) => (
            <M3Switch
              key={key} checked={!!notif[key]}
              onChange={(v) => setNotif((prev) => ({ ...prev, [key]: v }))}
              label={L(locale, en, ar)}
              description={locale === "ar" ? undefined : hint}
            />
          ))}
          <M3Button fullWidth loading={busy} className="mt-3"
            onClick={async () => {
              setBusy(true); setError(null);
              try {
                await patchMe({ notification_preferences: notif });
                setNotifOpen(false); setSaved(true);
              } catch (err) {
                setError(errorMessage(err, locale));
              } finally { setBusy(false); }
            }}>
            {L(locale, "Save Preferences", "حفظ التفضيلات")}
          </M3Button>
        </div>
      </M3BottomSheet>

      <M3Dialog
        open={deleteOpen} onClose={() => setDeleteOpen(false)}
        icon="delete" destructive
        title={L(locale, "Delete Account?", "حذف الحساب؟")}
        confirmLabel={L(locale, "Delete", "حذف")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={async () => {
          setDeleteOpen(false);
          setError(L(locale,
            "Account deletion is handled by support so your medical records can be archived per MOH retention rules. Please contact the clinic.",
            "يتم حذف الحساب عبر الدعم حتى تُؤرشف سجلاتك الطبية وفق قواعد الاحتفاظ. يرجى التواصل مع العيادة."));
        }}
      >
        <p className="text-body-md text-on-surface-variant">
          {L(locale,
            "Your account will be closed and you will be signed out on all devices. Medical records are archived, not erased, per MOH retention regulation (10 years).",
            "سيُغلق حسابك وسيتم تسجيل خروجك من جميع الأجهزة. السجلات الطبية تُؤرشف ولا تُمحى وفق لوائح الاحتفاظ (10 سنوات).")}
        </p>
      </M3Dialog>
    </div>
  );

  return (
    <M3AppShell title={L(locale, "Settings & Preferences", "الإعدادات والتفضيلات")} activePath="/account">
      {content}
    </M3AppShell>
  );
}

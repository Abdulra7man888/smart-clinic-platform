"use client";

import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { useTheme } from "@/lib/theme";
import {
  M3AppShell,
  M3Button,
  M3Card,
  M3CardContent,
  M3CardHeader,
  M3SegmentedButton,
} from "@/components/m3";
import {
  ColorSwatches,
  IconGrid,
  Section,
  ShapeAndElevation,
  TypographyScale,
} from "./DesignSystemFoundations";
import {
  ActionsShowcase,
  InputsShowcase,
  NavigationShowcase,
  OverlaysShowcase,
  StatesShowcase,
} from "./DesignSystemShowcase";

export function DesignSystemView() {
  const { preference, resolvedTheme, setPreference } = useTheme();
  const { locale, setLocale } = useI18n();
  const { user } = useAuth();
  const ar = locale === "ar";
  return (
    <M3AppShell
      title={ar ? "نظام التصميم" : "Design System"}
      subtitle="Material Design 3 · Figma Foundations & Components"
      clinicLabels={{
        "al-shifa-riyadh": ar ? "الشفاء — الرياض" : "Al-Shifa Riyadh",
        "al-shifa-jeddah": ar ? "الشفاء — جدة" : "Al-Shifa Jeddah",
      }}
      onNotifications={() => undefined}
      notificationBadge={3}
      fab={{ label: ar ? "زيارة جديدة" : "Book visit" }}
    >
      <div className="flex flex-col gap-12 pb-8">
        <div className="flex flex-wrap items-center gap-4">
          <M3SegmentedButton
            ariaLabel="Theme"
            value={resolvedTheme}
            onChange={(v) => setPreference(v === "dark" ? "Dark" : "Light")}
            segments={[
              { value: "light", label: `Light${preference === "System" ? " (System)" : ""}` },
              { value: "dark", label: "Dark" },
            ]}
          />
          <M3SegmentedButton
            ariaLabel="Language and direction"
            value={locale}
            onChange={(v) => setLocale(v as "en" | "ar")}
            segments={[
              { value: "en", label: "EN · LTR" },
              { value: "ar", label: "AR · RTL" },
            ]}
          />
          <p className="text-body-md text-on-surface-variant">
            {user
              ? `${ar ? "الدور" : "Role"}: ${user.role} · ${ar && user.full_name_ar ? user.full_name_ar : user.full_name}`
              : ar
                ? "غير مسجل الدخول"
                : "Signed out"}
          </p>
        </div>

        <M3Card variant="outlined">
          <M3CardHeader
            title={ar ? "عيادة الشفاء — الطب الاتصالي" : "Al-Shifa — Telemedicine"}
            subtitle={
              ar
                ? "تحقق بصري من أسس ومكونات Material Design 3"
                : "Visual check of M3 foundations and components vs Figma"
            }
          />
          <M3CardContent>
            <p className="text-body-lg text-on-surface">
              {ar
                ? "غداً ١٠:٣٠ — زيارة فيديو، طب القلب"
                : "Tomorrow 10:30 — Video visit, Cardiology"}
            </p>
            <div className="flex gap-2 pt-3">
              <M3Button icon="videocam">{ar ? "انضم" : "Join Visit"}</M3Button>
              <M3Button variant="outlined" trailingIcon="arrow_forward">
                {ar ? "التفاصيل" : "Details"}
              </M3Button>
            </div>
          </M3CardContent>
        </M3Card>

        <Section title="Color roles (26:26 / 26:180)">
          <ColorSwatches />
        </Section>
        <Section title="Typography — Roboto / Cairo RTL">
          <TypographyScale />
        </Section>
        <Section title="Material Symbols — 52 icons (29:80)">
          <IconGrid />
        </Section>
        <Section title="Shape & elevation">
          <ShapeAndElevation />
        </Section>
        <ActionsShowcase />
        <InputsShowcase />
        <OverlaysShowcase />
        <NavigationShowcase />
        <StatesShowcase />
      </div>
    </M3AppShell>
  );
}

"use client";

import { useEffect, useState } from "react";
import Link from "next/link";
import { M3Badge, M3BrandMark, M3Button, M3Card, M3Row, M3SegmentedButton } from "@/components/m3";
import { DesignSystemView } from "@/features/preview/DesignSystemView";
import { TestCoverScreen } from "@/features/preview/TestCoverScreen";
import { useI18n } from "@/lib/i18n";
import { CANONICAL_SCREENS } from "@/lib/screen-registry";

type DevView = "preview" | "tokens" | "directory";

export default function HomePage() {
  const { locale, toggleLocale } = useI18n();
  const ar = locale === "ar";
  const isDev = process.env.NODE_ENV === "development";
  const [devView, setDevView] = useState<DevView>("preview");

  useEffect(() => {
    if (!isDev || typeof window === "undefined") return;
    const param = new URLSearchParams(window.location.search).get("view");
    if (param === "tokens" || param === "directory" || param === "preview") {
      setDevView(param);
    }
  }, [isDev]);

  if (isDev && devView === "preview") {
    return (
      <div className="min-h-dvh bg-surface">
        <div className="flex flex-wrap items-center justify-center gap-2 border-b border-outline-variant bg-surface-container-low px-4 py-2">
          <M3SegmentedButton
            ariaLabel={ar ? "وضع الصفحة الرئيسية" : "Home view mode"}
            value={devView}
            onChange={(v) => setDevView(String(v) as DevView)}
            segments={[
              { value: "preview", label: ar ? "غلاف الاختبار" : "Test Cover" },
              { value: "tokens", label: ar ? "نظام التصميم" : "M3 Design System" },
              { value: "directory", label: ar ? "دليل الشاشات" : "63-Screen Directory" },
            ]}
          />
        </div>
        <TestCoverScreen />
      </div>
    );
  }

  if (isDev && devView === "tokens") {
    return (
      <div className="min-h-dvh bg-surface">
        <div className="flex flex-wrap items-center justify-center gap-2 border-b border-outline-variant bg-surface-container-low px-4 py-2">
          <M3SegmentedButton
            ariaLabel={ar ? "وضع الصفحة الرئيسية" : "Home view mode"}
            value={devView}
            onChange={(v) => setDevView(String(v) as DevView)}
            segments={[
              { value: "preview", label: ar ? "غلاف الاختبار" : "Test Cover" },
              { value: "tokens", label: ar ? "نظام التصميم" : "M3 Design System" },
              { value: "directory", label: ar ? "دليل الشاشات" : "63-Screen Directory" },
            ]}
          />
        </div>
        <DesignSystemView />
      </div>
    );
  }

  return (
    <main className="min-h-dvh bg-surface px-4 py-8 text-on-surface lg:px-8">
      <div className="mx-auto grid max-w-[1160px] gap-6">
        {isDev && (
          <div className="flex justify-center">
            <M3SegmentedButton
              ariaLabel={ar ? "وضع الصفحة الرئيسية" : "Home view mode"}
              value={devView}
              onChange={(v) => setDevView(String(v) as DevView)}
              segments={[
                { value: "preview", label: ar ? "غلاف الاختبار" : "Test Cover" },
                { value: "tokens", label: ar ? "نظام التصميم" : "M3 Design System" },
                { value: "directory", label: ar ? "دليل الشاشات" : "63-Screen Directory" },
              ]}
            />
          </div>
        )}
        <header className="flex flex-wrap items-center justify-between gap-4 rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-5">
          <M3BrandMark
            title={ar ? "منصة الشفاء للعيادات الذكية والطب الاتصالي" : "Al-Shifa Smart Clinic & Telemedicine"}
            subtitle={
              ar
                ? `${CANONICAL_SCREENS.length} شاشة قياسية · Material Design 3`
                : `${CANONICAL_SCREENS.length} canonical screens · Material Design 3`
            }
          />
          <div className="flex flex-wrap items-center gap-2">
            <Link href="/login">
              <M3Button variant="filled" icon="login">
                {ar ? "تسجيل الدخول" : "Sign In"}
              </M3Button>
            </Link>
            <Link href="/signup">
              <M3Button variant="outlined" icon="person_add">
                {ar ? "إنشاء حساب" : "Sign Up"}
              </M3Button>
            </Link>
            <M3Button variant="neutral" icon="language" onClick={toggleLocale}>
              {ar ? "English" : "العربية"}
            </M3Button>
          </div>
        </header>

        <M3Card
          variant="outlined"
          title={ar ? "دليل الشاشات القياسية" : "Canonical Screen Directory"}
          aside={<M3Badge tone="primary">{CANONICAL_SCREENS.length}</M3Badge>}
        >
          <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
            {CANONICAL_SCREENS.map((s) => (
              <Link key={s.id} href={s.route.replace(/\[[^\]]+\]/g, "demo")} className="block">
                <M3Row
                  title={`${s.id} — ${s.title}`}
                  detail={`${s.workspace} · ${s.route}`}
                />
              </Link>
            ))}
          </div>
        </M3Card>
      </div>
    </main>
  );
}

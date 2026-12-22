"use client";

/**
 * Centered auth frame — Figma Page 03 (412px mobile frames; centered
 * 412–440px column on desktop bg-surface). Al-Shifa brand header,
 * EN/AR language pill, Light/Dark toggle. NO sidebar on auth pages,
 * no Android status/gesture chrome.
 */
import type { ReactNode } from "react";
import { useRouter } from "next/navigation";
import { M3Icon, M3IconButton } from "@/components/m3";
import { useI18n } from "@/lib/i18n";
import { useTheme } from "@/lib/theme";
import { L } from "./auth-api";

export function BrandHeader({
  showBack = false,
  step,
}: {
  showBack?: boolean;
  step?: 1 | 2 | 3;
}) {
  const { locale, toggleLocale } = useI18n();
  const { resolvedTheme, toggleTheme } = useTheme();
  const router = useRouter();
  return (
    <header className="flex items-center gap-2">
      {showBack ? (
        <button
          type="button"
          onClick={() => router.back()}
          className="flex h-10 items-center gap-1.5 rounded-m3-full px-2 text-title-sm text-on-surface hover:bg-surface-container-high"
        >
          <M3Icon name="arrow_back" size={20} />
          <span>{L(locale, "Back", "رجوع")}</span>
        </button>
      ) : (
        <>
          <span className="grid size-8 place-items-center rounded-m3-sm bg-primary text-on-primary">
            <M3Icon name="add" size={20} weight={600} />
          </span>
          <span className="text-title-md text-on-surface">
            {L(locale, "Al-Shifa", "الشفاء")}
          </span>
        </>
      )}
      <span className="flex-1" />
      {step && (
        <div className="flex items-center gap-1.5" aria-hidden>
          {[1, 2, 3].map((n) => (
            <span
              key={n}
              className={
                n === step
                  ? "h-1 w-6 rounded-m3-full bg-primary"
                  : "h-1 w-3 rounded-m3-full bg-outline-variant"
              }
            />
          ))}
        </div>
      )}
      {step && <span className="flex-1" />}
      <M3IconButton
        variant="standard"
        icon="dark_mode"
        label={L(locale,
          resolvedTheme === "dark" ? "Switch to light mode" : "Switch to dark mode",
          resolvedTheme === "dark" ? "الوضع الفاتح" : "الوضع الداكن")}
        onClick={toggleTheme}
      />
      <button
        type="button"
        onClick={toggleLocale}
        className="flex h-8 items-center gap-1.5 rounded-m3-full bg-surface-container-high px-3 text-label-md text-on-surface"
      >
        <M3Icon name="language" size={16} className="text-primary" />
        <span>EN | العربية</span>
      </button>
    </header>
  );
}

export function M3AuthFrame({
  children, showBack = false, wide = false, step,
}: {
  children: ReactNode;
  showBack?: boolean;
  wide?: boolean;
  step?: 1 | 2 | 3;
}) {
  return (
    <main className="min-h-dvh bg-surface text-on-surface">
      <div
        className={`mx-auto flex min-h-dvh w-full flex-col gap-5 px-5 py-5 sm:px-8 ${
          wide ? "max-w-[640px]" : "max-w-[440px]"
        }`}
      >
        <BrandHeader showBack={showBack} step={step} />
        {children}
      </div>
    </main>
  );
}

export function AuthHeading({
  title, subtitle, chip,
}: {
  title: string;
  subtitle?: string;
  chip?: ReactNode;
}) {
  return (
    <div className="flex flex-col items-start gap-2 pt-2">
      {chip}
      <h1 className="text-headline-md text-on-surface">{title}</h1>
      {subtitle && (
        <p className="text-body-md text-on-surface-variant">{subtitle}</p>
      )}
    </div>
  );
}

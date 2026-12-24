"use client";

import React, { useState } from "react";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { M3Icon } from "@/components/m3/M3Icon";
import { useI18n } from "@/lib/i18n";
import { useTheme } from "@/lib/theme";
import { useWorkspaceMode, type ViewportPreviewMode } from "@/lib/workspace-mode";

const FRAME_WIDTHS: Record<Exclude<ViewportPreviewMode, "responsive">, number> = {
  desktop: 1440,
  tablet: 900,
  mobile: 412,
};

/**
 * Viewport container & development preview wrapper.
 * - In production (NODE_ENV !== "development"), renders children inside a
 *   full-viewport `@container` wrapper so all M3 `@min-[768px]` / `@min-[1024px]`
 *   responsive breakpoints (Navigation Drawer, Navigation Rail, Bottom Bar) work identically.
 * - In development, also enables 1440px Desktop / 900px Tablet (Rail) / 412px Mobile
 *   container-query inspection from /preview plus a collapsible Test Cover return pill.
 */
export function DevPreviewFrame({ children }: { children: React.ReactNode }) {
  const pathname = usePathname();
  const { locale, toggleLocale } = useI18n();
  const { resolvedTheme, toggleTheme } = useTheme();
  const { viewportPreview, setViewportPreview, statePreview, setStatePreview } = useWorkspaceMode();
  const [collapsed, setCollapsed] = useState(false);

  if (process.env.NODE_ENV !== "development") {
    return <div className="@container min-h-dvh">{children}</div>;
  }

  const ar = locale === "ar";
  const isCover = pathname === "/";
  const framed = !isCover && viewportPreview !== "responsive";
  const frameWidth = framed ? FRAME_WIDTHS[viewportPreview] : undefined;

  return (
    <>
      {framed ? (
        <div className="min-h-dvh bg-surface-container-highest px-3 pb-10 pt-14">
          <div className="fixed inset-x-0 top-0 z-50 flex h-12 items-center justify-between gap-2 border-b border-outline-variant bg-surface-container-low/95 px-3 backdrop-blur">
            <div className="flex items-center gap-2">
              <Link
                href="/"
                onClick={() => setStatePreview("")}
                className="inline-flex h-8 items-center gap-1.5 rounded-m3-full bg-primary px-3 text-label-md text-on-primary hover:opacity-95"
              >
                <M3Icon name="dashboard" size={16} />
                <span>{ar ? "غلاف الاختبار" : "Test Cover"}</span>
              </Link>
              <span className="hidden text-label-sm text-on-surface-variant sm:inline">
                {viewportPreview === "desktop"
                  ? "Desktop · 1440px"
                  : viewportPreview === "tablet"
                    ? "Tablet Rail · 900px"
                    : "Mobile · 412px"}
              </span>
            </div>

            <div className="flex items-center gap-1.5">
              {(["desktop", "tablet", "mobile", "responsive"] as const).map((vp) => (
                <button
                  key={vp}
                  type="button"
                  onClick={() => setViewportPreview(vp)}
                  className={`h-8 rounded-m3-full px-2.5 text-label-sm transition-colors ${
                    viewportPreview === vp
                      ? "bg-secondary-container text-on-secondary-container"
                      : "text-on-surface-variant hover:bg-surface-container-high"
                  }`}
                >
                  {vp === "responsive" ? (ar ? "تلقائي" : "Full") : vp === "desktop" ? "1440" : vp === "tablet" ? "900" : "412"}
                </button>
              ))}
              <button
                type="button"
                onClick={toggleTheme}
                className="grid size-8 place-items-center rounded-m3-full bg-surface-container-high text-on-surface hover:bg-surface-container-highest"
                aria-label={ar ? "تبديل المظهر" : "Toggle theme"}
              >
                <M3Icon name="dark_mode" size={16} />
              </button>
              <button
                type="button"
                onClick={toggleLocale}
                className="h-8 rounded-m3-full bg-surface-container-high px-2.5 text-label-sm text-on-surface hover:bg-surface-container-highest"
              >
                {ar ? "EN" : "عربي"}
              </button>
              {statePreview && (
                <button
                  type="button"
                  onClick={() => setStatePreview("")}
                  className="h-8 rounded-m3-full bg-error-container px-2.5 text-label-sm text-on-error-container"
                >
                  {ar ? "إنهاء الحالة" : `Clear: ${statePreview}`}
                </button>
              )}
            </div>
          </div>

          <div
            data-preview-frame={viewportPreview}
            className="@container relative mx-auto min-h-[calc(100dvh-96px)] overflow-hidden rounded-[24px] border border-outline-variant bg-surface shadow-m3-3 transform-gpu"
            style={{ width: `min(100%, ${frameWidth}px)` }}
          >
            {children}
          </div>
        </div>
      ) : (
        <div className="@container min-h-dvh">
          {children}
          {!isCover && (
            <div className="fixed bottom-4 end-4 z-40 hidden md:flex items-center gap-1.5">
              {!collapsed && (
                <Link
                  href="/"
                  className="inline-flex h-9 items-center gap-1.5 rounded-m3-full border border-outline-variant bg-surface-container-high/95 px-3 text-label-md text-on-surface shadow-m3-2 backdrop-blur hover:bg-surface-container-highest"
                >
                  <M3Icon name="dashboard" size={16} className="text-primary" />
                  <span>{ar ? "غلاف الاختبار" : "Test Cover"}</span>
                  <span className="text-label-sm text-on-surface-variant">
                    ({resolvedTheme === "dark" ? "Dark" : "Light"})
                  </span>
                </Link>
              )}
              <button
                type="button"
                onClick={() => setCollapsed((c) => !c)}
                aria-label={collapsed ? "Show Test Cover shortcut" : "Hide Test Cover shortcut"}
                className="grid size-9 place-items-center rounded-m3-full border border-outline-variant bg-surface-container-high/95 text-on-surface-variant shadow-m3-2 hover:bg-surface-container-highest"
              >
                <M3Icon name={collapsed ? "dashboard" : "close"} size={16} />
              </button>
            </div>
          )}
        </div>
      )}
    </>
  );
}

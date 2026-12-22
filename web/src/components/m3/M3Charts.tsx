"use client";

import React from "react";
import { M3StatusBadge } from "./M3DataDisplay";
import { cx } from "./utils";

export interface M3RangeBarProps {
  label: string;
  value: number;
  unit: string;
  min: number;
  max: number;
  safeMin: number;
  safeMax: number;
  safeLabel: string;
  status: string;
  locale?: "en" | "ar";
  className?: string;
}

/**
 * Visual Lab Reference-Range Bar.
 * Shows the patient's exact value marker relative to the highlighted healthy
 * zone so non-clinical users understand lab numbers at a glance.
 */
export function M3RangeBar({
  label,
  value,
  unit,
  min,
  max,
  safeMin,
  safeMax,
  safeLabel,
  status,
  locale = "en",
  className,
}: M3RangeBarProps) {
  const span = Math.max(max - min, 0.001);
  const clampPct = (v: number) => Math.max(0, Math.min(100, ((v - min) / span) * 100));
  const safeStartPct = clampPct(safeMin);
  const safeWidthPct = Math.max(4, clampPct(safeMax) - safeStartPct);
  const valuePct = clampPct(value);
  const inRange = value >= safeMin && value <= safeMax;

  return (
    <div
      className={cx(
        "grid gap-2.5 rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-4",
        className,
      )}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <p className="text-title-sm text-on-surface">{label}</p>
          <p className="text-body-sm text-on-surface-variant">
            {locale === "ar" ? `المدى الطبيعي: ${safeLabel}` : `Healthy range: ${safeLabel}`}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <strong className="text-title-md text-on-surface">
            {value} <span className="text-body-sm font-normal text-on-surface-variant">{unit}</span>
          </strong>
          <M3StatusBadge status={status} locale={locale} />
        </div>
      </div>

      <div
        role="img"
        aria-label={`${label}: ${value} ${unit}, healthy range ${safeLabel}`}
        dir="ltr"
        className="relative h-3 w-full rounded-m3-full bg-surface-container-high"
      >
        <div
          className="absolute top-0 h-full rounded-m3-full bg-success-container"
          style={{ left: `${safeStartPct}%`, width: `${safeWidthPct}%` }}
        />
        <span
          className={cx(
            "absolute top-1/2 size-4 -translate-x-1/2 -translate-y-1/2 rounded-m3-full border-2 border-surface-container-lowest shadow-m3-1",
            inRange ? "bg-success" : "bg-warning",
          )}
          style={{ left: `${valuePct}%` }}
        />
      </div>

      <div dir="ltr" className="flex justify-between text-[11px] text-on-surface-variant">
        <span>{min} {unit}</span>
        <span>{max} {unit}</span>
      </div>
    </div>
  );
}

export interface M3BarPoint {
  label: string;
  value: number;
  displayValue?: string;
}

export interface M3BarTrendChartProps {
  title: string;
  subtitle?: string;
  points: M3BarPoint[];
  unit?: string;
  tone?: "primary" | "success";
  className?: string;
}

/**
 * Lightweight, accessible Material 3 bar trend chart (zero heavy dependencies).
 * Adapts cleanly across Mobile (412px), Tablet (900px), and Desktop (1440px).
 */
export function M3BarTrendChart({
  title,
  subtitle,
  points,
  unit = "",
  tone = "primary",
  className,
}: M3BarTrendChartProps) {
  const maxVal = Math.max(...points.map((p) => p.value), 1);

  return (
    <section
      className={cx(
        "min-w-0 rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-4",
        className,
      )}
    >
      <div className="mb-4 flex flex-wrap items-baseline justify-between gap-2">
        <h2 className="text-title-md text-on-surface">{title}</h2>
        {subtitle && <span className="text-body-sm text-on-surface-variant">{subtitle}</span>}
      </div>

      <div
        role="img"
        aria-label={`${title}: ${points.map((p) => `${p.label} ${p.displayValue ?? `${p.value}${unit}`}`).join(", ")}`}
        className="grid h-40 items-end gap-2 pt-4"
        style={{ gridTemplateColumns: `repeat(${points.length}, minmax(0, 1fr))` }}
      >
        {points.map((pt, idx) => {
          const pct = Math.max(10, Math.round((pt.value / maxVal) * 100));
          const isLatest = idx === points.length - 1;
          return (
            <div key={pt.label} className="flex h-full flex-col items-center justify-end gap-1.5">
              <span className="truncate text-[11px] font-medium text-on-surface-variant">
                {pt.displayValue ?? `${pt.value}${unit}`}
              </span>
              <div className="flex w-full flex-1 items-end justify-center">
                <div
                  className={cx(
                    "w-full max-w-[38px] rounded-t-m3-sm transition-all",
                    isLatest
                      ? tone === "success"
                        ? "bg-success"
                        : "bg-primary"
                      : tone === "success"
                        ? "bg-success-container"
                        : "bg-primary-container",
                  )}
                  style={{ height: `${pct}%` }}
                />
              </div>
              <span className="truncate text-label-sm text-on-surface-variant">{pt.label}</span>
            </div>
          );
        })}
      </div>
    </section>
  );
}

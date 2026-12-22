"use client";

import { M3Icon, type M3IconName } from "@/components/m3";
import type { ReactNode } from "react";

export function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-4">
      <h2 className="text-headline-sm text-on-surface">{title}</h2>
      {children}
    </section>
  );
}

/** All semantic color roles from Figma 26:26 / 26:180 (+ aliased roles). */
const COLOR_ROLES = [
  "primary", "on-primary", "primary-container", "on-primary-container",
  "secondary", "on-secondary", "secondary-container", "on-secondary-container",
  "tertiary", "on-tertiary", "tertiary-container", "on-tertiary-container",
  "error", "on-error", "error-container", "on-error-container",
  "success", "on-success", "success-container", "on-success-container",
  "warning", "on-warning", "warning-container", "on-warning-container",
  "surface", "surface-dim", "surface-bright", "surface-container-lowest",
  "surface-container-low", "surface-container", "surface-container-high",
  "surface-container-highest", "on-surface", "on-surface-variant",
  "outline", "outline-variant", "inverse-surface", "inverse-on-surface",
  "inverse-primary", "primary-fixed", "on-primary-fixed", "media-stage",
] as const;

export function ColorSwatches() {
  return (
    <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-4">
      {COLOR_ROLES.map((role) => (
        <div
          key={role}
          className="overflow-hidden rounded-m3-md border border-outline-variant"
        >
          <div
            className="h-14"
            style={{ background: `var(--m3-${role})` }}
            aria-hidden
          />
          <p className="bg-surface-container-low px-3 py-2 text-label-md text-on-surface">
            {role}
          </p>
        </div>
      ))}
    </div>
  );
}

const TYPE_ROWS: Array<[string, string]> = [
  ["text-display-lg", "Display Large 57/64"],
  ["text-display-md", "Display Medium 45/52"],
  ["text-display-sm", "Display Small 36/44"],
  ["text-headline-lg", "Headline Large 32/40"],
  ["text-headline-md", "Headline Medium 28/36"],
  ["text-headline-sm", "Headline Small 24/32"],
  ["text-title-lg", "Title Large 22/28"],
  ["text-title-md", "Title Medium 16/24"],
  ["text-title-sm", "Title Small 14/20"],
  ["text-body-lg", "Body Large 16/24 — Smart Clinic telemedicine"],
  ["text-body-md", "Body Medium 14/20 — Smart Clinic telemedicine"],
  ["text-body-sm", "Body Small 12/16 — Smart Clinic telemedicine"],
  ["text-label-lg", "Label Large 14/20"],
  ["text-label-md", "Label Medium 12/16"],
  ["text-label-sm", "Label Small 11/16"],
];

export function TypographyScale() {
  return (
    <div className="flex flex-col gap-2 overflow-hidden">
      {TYPE_ROWS.map(([cls, label]) => (
        <p key={cls} className={`${cls} truncate text-on-surface`}>
          {label}
        </p>
      ))}
      <p className="text-body-md text-on-surface-variant">
        Toggle AR/RTL above: Cairo takes over with taller Arabic line-heights.
      </p>
    </div>
  );
}

export const ALL_ICONS: M3IconName[] = [
  "home", "search", "calendar", "folder", "person", "notifications",
  "stethoscope", "videocam", "videocam_off", "mic", "mic_off", "call_end",
  "screen_share", "person_add", "record", "chat", "hearing", "lock",
  "visibility", "visibility_off", "fingerprint", "verified", "shield",
  "warning", "error", "check_circle", "check", "close", "add", "edit",
  "delete", "upload", "download", "qr_code", "medication", "science",
  "monitor_heart", "auto_awesome", "dashboard", "meeting_room", "receipt",
  "payments", "settings", "dark_mode", "language", "arrow_back",
  "arrow_forward", "chevron_right", "chevron_left", "send", "send_rtl", "star",
];

export function IconGrid() {
  return (
    <div className="grid grid-cols-4 gap-2 sm:grid-cols-6 lg:grid-cols-8">
      {ALL_ICONS.map((name) => (
        <div
          key={name}
          className="flex flex-col items-center gap-1 rounded-m3-md bg-surface-container-low px-1 py-3 text-on-surface"
        >
          <M3Icon name={name} size={24} />
          <span className="max-w-full truncate text-label-sm text-on-surface-variant">
            {name}
          </span>
        </div>
      ))}
    </div>
  );
}

export function ShapeAndElevation() {
  const radii = ["xs", "sm", "md", "lg", "xl", "full"] as const;
  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-wrap items-end gap-4">
        {radii.map((r) => (
          <figure key={r} className="flex flex-col items-center gap-2">
            <div
              className="size-16 bg-primary-container"
              style={{ borderRadius: `var(--m3-radius-${r})` }}
            />
            <figcaption className="text-label-md text-on-surface-variant">
              m3-{r}
            </figcaption>
          </figure>
        ))}
      </div>
      <div className="flex flex-wrap gap-6">
        {[1, 2, 3, 4, 5].map((level) => (
          <figure key={level} className="flex flex-col items-center gap-2">
            <div
              className="size-16 rounded-m3-md bg-surface-container-low"
              style={{ boxShadow: `var(--m3-elevation-${level})` }}
            />
            <figcaption className="text-label-md text-on-surface-variant">
              shadow-m3-{level}
            </figcaption>
          </figure>
        ))}
      </div>
    </div>
  );
}

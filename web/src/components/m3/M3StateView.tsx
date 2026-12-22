"use client";

import type { ReactNode } from "react";
import { M3Button } from "./M3Button";
import { M3Icon, type M3IconName } from "./M3Icon";
import { cx } from "./utils";

/**
 * Global UI states — Figma Page 09 (49:2 light / 49:574 dark):
 * loading skeleton, empty visits, 409 time-slot-taken, audio-only,
 * incorrect code, reconnecting/offline, payment declined, camera access,
 * auto-refunded, generic error/validation.
 */
export type M3StateVariant =
  | "loading" | "empty" | "error" | "conflict" | "offline"
  | "audioOnly" | "incorrectCode" | "paymentDeclined"
  | "cameraAccess" | "autoRefunded";

const PRESETS: Record<
  Exclude<M3StateVariant, "loading">,
  { icon: M3IconName; tone: string; title: string; description: string; action?: string }
> = {
  empty: {
    icon: "calendar", tone: "bg-primary-container text-on-primary-container",
    title: "No visits yet",
    description: "Your upcoming and past visits will appear here.",
    action: "Find a Doctor",
  },
  error: {
    icon: "error", tone: "bg-error-container text-on-error-container",
    title: "Something went wrong",
    description: "Please check your details and try again.",
    action: "Retry",
  },
  conflict: {
    icon: "calendar", tone: "bg-warning-container text-on-warning-container",
    title: "Time slot taken",
    description: "Another patient just booked this slot (409). Please pick a different time.",
    action: "Choose Another Time",
  },
  offline: {
    icon: "hearing", tone: "bg-surface-container-high text-on-surface-variant",
    title: "Reconnecting…",
    description: "You appear to be offline. We'll reconnect automatically.",
  },
  audioOnly: {
    icon: "mic", tone: "bg-tertiary-container text-on-tertiary-container",
    title: "Audio-only mode",
    description: "Your connection is slow, so video is paused. Audio continues.",
    action: "Try Video Again",
  },
  incorrectCode: {
    icon: "lock", tone: "bg-error-container text-on-error-container",
    title: "Incorrect code",
    description: "The verification code doesn't match. Check it and try again.",
    action: "Resend Code",
  },
  paymentDeclined: {
    icon: "payments", tone: "bg-error-container text-on-error-container",
    title: "Payment declined",
    description: "Your bank declined this payment. No charge was made.",
    action: "Try Another Card",
  },
  cameraAccess: {
    icon: "videocam_off", tone: "bg-warning-container text-on-warning-container",
    title: "Camera access needed",
    description: "Allow camera and microphone access to join the video visit.",
    action: "Open Settings",
  },
  autoRefunded: {
    icon: "receipt", tone: "bg-success-container text-on-success-container",
    title: "Auto-refunded",
    description: "This visit was cancelled, so your payment was refunded automatically.",
  },
};

export interface M3StateViewProps {
  variant: M3StateVariant;
  title?: ReactNode;
  description?: ReactNode;
  actionLabel?: string;
  onAction?: () => void;
  secondaryLabel?: string;
  onSecondary?: () => void;
  className?: string;
}

export function M3StateView({
  variant, title, description, actionLabel, onAction,
  secondaryLabel, onSecondary, className,
}: M3StateViewProps) {
  if (variant === "loading") {
    return (
      <div
        role="status"
        aria-label={typeof title === "string" ? title : "Loading"}
        className={cx("flex w-full flex-col gap-4 p-4", className)}
      >
        <div className="flex items-center gap-3">
          <div className="m3-skeleton size-12 rounded-m3-full bg-surface-container-high" />
          <div className="flex flex-1 flex-col gap-2">
            <div className="m3-skeleton h-4 w-2/5 rounded-m3-xs bg-surface-container-high" />
            <div className="m3-skeleton h-3 w-3/5 rounded-m3-xs bg-surface-container" />
          </div>
        </div>
        {[0, 1, 2].map((i) => (
          <div key={i} className="m3-skeleton h-24 rounded-m3-md bg-surface-container" />
        ))}
        <span className="sr-only">{title ?? "Loading…"}</span>
      </div>
    );
  }

  const preset = PRESETS[variant];
  const action = actionLabel ?? (onAction ? preset.action : undefined);
  return (
    <div
      role={variant === "error" || variant === "conflict" ? "alert" : "status"}
      className={cx(
        "flex min-w-0 max-w-full flex-col items-center gap-3 px-4 py-10 text-center @min-[480px]:px-6 @min-[480px]:py-12",
        className,
      )}
    >
      <span className={cx("grid size-20 place-items-center rounded-m3-full", preset.tone)}>
        <M3Icon name={preset.icon} size={40} />
      </span>
      <h2 className="text-headline-sm text-on-surface">{title ?? preset.title}</h2>
      <p className="max-w-[420px] text-body-md text-on-surface-variant">
        {description ?? preset.description}
      </p>
      {(action || secondaryLabel) && (
        <div className="flex flex-wrap items-center justify-center gap-2 pt-2">
          {action && <M3Button onClick={onAction}>{action}</M3Button>}
          {secondaryLabel && (
            <M3Button variant="outlined" onClick={onSecondary}>
              {secondaryLabel}
            </M3Button>
          )}
        </div>
      )}
    </div>
  );
}

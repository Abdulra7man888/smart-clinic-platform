"use client";

import type { ReactNode } from "react";
import { M3Icon, type M3IconName } from "./M3Icon";
import { cx, focusRing } from "./utils";

/**
 * Clinical safety banners — Figma 30:249 (variants 30:226 critical allergy,
 * 30:234 warning, 30:242 AI-assist). Radius 12, 16/12 padding, 22px icon,
 * label-large title + body-small description.
 * `breakGlass` is the solid error banner for emergency override states.
 */
export type M3SafetyVariant =
  | "critical" | "breakGlass" | "warning" | "info" | "ai" | "success";

const VARIANTS: Record<
  M3SafetyVariant,
  { box: string; icon: M3IconName; role: "alert" | "status" }
> = {
  critical: { box: "bg-error-container text-on-error-container", icon: "error", role: "alert" },
  breakGlass: { box: "bg-error text-on-error", icon: "warning", role: "alert" },
  warning: { box: "bg-warning-container text-on-warning-container", icon: "warning", role: "alert" },
  info: { box: "bg-tertiary-container text-on-tertiary-container", icon: "hearing", role: "status" },
  ai: { box: "bg-primary-container text-on-primary-container", icon: "auto_awesome", role: "status" },
  success: { box: "bg-success-container text-on-success-container", icon: "check_circle", role: "status" },
};

export interface M3SafetyBannerProps {
  variant?: M3SafetyVariant;
  title: ReactNode;
  description?: ReactNode;
  icon?: M3IconName;
  action?: ReactNode;
  onDismiss?: () => void;
  dismissLabel?: string;
  className?: string;
}

export function M3SafetyBanner({
  variant = "warning",
  title,
  description,
  icon,
  action,
  onDismiss,
  dismissLabel = "Dismiss",
  className,
}: M3SafetyBannerProps) {
  const v = VARIANTS[variant];
  return (
    <div
      role={v.role}
      className={cx(
        "flex items-center gap-3 rounded-m3-md px-4 py-3",
        v.box,
        className,
      )}
    >
      <M3Icon name={icon ?? v.icon} size={22} filled={variant === "critical"} />
      <div className="min-w-0 flex-1">
        <p className="text-label-lg">{title}</p>
        {description && <p className="text-body-sm opacity-90">{description}</p>}
      </div>
      {action}
      {onDismiss && (
        <button
          type="button"
          aria-label={dismissLabel}
          onClick={onDismiss}
          className={cx(
            "grid size-10 shrink-0 place-items-center rounded-m3-full hover:bg-on-surface/10",
            focusRing,
          )}
        >
          <M3Icon name="close" size={20} />
        </button>
      )}
    </div>
  );
}

"use client";

import type { ReactNode } from "react";
import { M3Icon, type M3IconName } from "./M3Icon";
import { cx, focusRing } from "./utils";

/**
 * Chips & clinical status badges — Figma 30:115: 32px height, radius 8.
 * Interactive: assist / filter / input / suggestion.
 * Non-interactive status badges: success / warning / error / info / neutral.
 */
export type M3ChipVariant =
  | "assist" | "filter" | "input" | "suggestion"
  | "success" | "warning" | "error" | "info" | "neutral";

const STATUS: Partial<Record<M3ChipVariant, string>> = {
  success: "bg-success-container text-on-success-container",
  warning: "bg-warning-container text-on-warning-container",
  error: "bg-error-container text-on-error-container",
  info: "bg-tertiary-container text-on-tertiary-container",
  neutral: "bg-surface-container-high text-on-surface-variant",
};

export interface M3ChipProps {
  variant?: M3ChipVariant;
  icon?: M3IconName;
  selected?: boolean;
  disabled?: boolean;
  onClick?: () => void;
  /** Input chips: shows a trailing close affordance. */
  onRemove?: () => void;
  removeLabel?: string;
  className?: string;
  children: ReactNode;
}

export function M3Chip({
  variant = "assist",
  icon,
  selected = false,
  disabled = false,
  onClick,
  onRemove,
  removeLabel = "Remove",
  className,
  children,
}: M3ChipProps) {
  const isStatus = variant in STATUS;
  const interactive = !isStatus && (!!onClick || variant === "filter" || variant === "input");
  const showCheck = variant === "filter" && selected;

  const classes = cx(
    "inline-flex h-8 items-center gap-2 rounded-m3-sm text-label-lg",
    icon || showCheck ? "ps-2 pe-4" : "px-4",
    onRemove && "pe-2",
    isStatus && STATUS[variant],
    !isStatus && selected &&
      "border border-transparent bg-secondary-container text-on-secondary-container",
    !isStatus && !selected &&
      "border border-outline-variant bg-transparent text-on-surface-variant",
    variant === "assist" && !selected && "text-on-surface",
    interactive && "hover:bg-on-surface-variant/8 active:bg-on-surface-variant/10",
    disabled && "pointer-events-none opacity-40",
    focusRing,
    className,
  );

  const content = (
    <>
      {showCheck ? (
        <M3Icon name="check" size={18} />
      ) : icon ? (
        <M3Icon name={icon} size={18} className={variant === "assist" ? "text-primary" : undefined} />
      ) : null}
      <span className="whitespace-nowrap">{children}</span>
      {onRemove && (
        <span
          role="button"
          tabIndex={disabled ? -1 : 0}
          aria-label={removeLabel}
          className="grid size-[18px] place-items-center rounded-m3-full hover:bg-on-surface/10"
          onClick={(e) => {
            e.stopPropagation();
            onRemove();
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              e.stopPropagation();
              onRemove();
            }
          }}
        >
          <M3Icon name="close" size={16} />
        </span>
      )}
    </>
  );

  if (interactive) {
    return (
      <button
        type="button"
        disabled={disabled}
        aria-pressed={variant === "filter" ? selected : undefined}
        onClick={onClick}
        className={classes}
      >
        {content}
      </button>
    );
  }
  return <span className={classes}>{content}</span>;
}

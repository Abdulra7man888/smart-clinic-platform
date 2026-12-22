"use client";

import type { ButtonHTMLAttributes, ReactNode } from "react";
import { M3Icon, type M3IconName } from "./M3Icon";
import { cx, focusRing } from "./utils";

/**
 * M3 buttons — Figma 30:29 (Button), 30:53 (Icon Button), 30:61 (FAB).
 * Button: 40px pill, label-large, 24px horizontal padding (16 with icon).
 * State layers use color-mix at M3 opacities (hover 8%, pressed 10%).
 */
export type M3ButtonVariant =
  | "filled" | "tonal" | "outlined" | "text" | "elevated" | "neutral" | "destructive";

const BUTTON_VARIANTS: Record<M3ButtonVariant, string> = {
  filled:
    "bg-primary text-on-primary hover:bg-[color-mix(in_srgb,var(--m3-on-primary)_8%,var(--m3-primary))] active:bg-[color-mix(in_srgb,var(--m3-on-primary)_10%,var(--m3-primary))]",
  tonal:
    "bg-secondary-container text-on-secondary-container hover:bg-[color-mix(in_srgb,var(--m3-on-secondary-container)_8%,var(--m3-secondary-container))] active:bg-[color-mix(in_srgb,var(--m3-on-secondary-container)_10%,var(--m3-secondary-container))]",
  outlined:
    "border border-outline bg-surface-container-lowest text-primary hover:bg-[color-mix(in_srgb,var(--m3-primary)_8%,var(--m3-surface-container-lowest))] active:bg-[color-mix(in_srgb,var(--m3-primary)_10%,var(--m3-surface-container-lowest))]",
  text: "text-primary hover:bg-[color-mix(in_srgb,var(--m3-primary)_8%,transparent)] active:bg-[color-mix(in_srgb,var(--m3-primary)_10%,transparent)]",
  elevated:
    "bg-surface-container-low text-primary shadow-m3-1 hover:shadow-m3-2 hover:bg-[color-mix(in_srgb,var(--m3-primary)_8%,var(--m3-surface-container-low))]",
  neutral:
    "bg-surface-container-high text-on-surface hover:bg-surface-container-highest",
  destructive:
    "bg-error text-on-error hover:bg-[color-mix(in_srgb,var(--m3-on-error)_8%,var(--m3-error))] active:bg-[color-mix(in_srgb,var(--m3-on-error)_10%,var(--m3-error))]",
};

export interface M3ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: M3ButtonVariant;
  icon?: M3IconName;
  trailingIcon?: M3IconName;
  loading?: boolean;
  fullWidth?: boolean;
  children: ReactNode;
}

export function M3Button({
  variant = "filled",
  icon,
  trailingIcon,
  loading = false,
  fullWidth = false,
  disabled,
  className,
  children,
  type = "button",
  ...rest
}: M3ButtonProps) {
  const isDisabled = disabled || loading;
  return (
    <button
      type={type}
      disabled={isDisabled}
      aria-busy={loading || undefined}
      className={cx(
        "inline-flex h-10 min-w-12 items-center justify-center gap-2 whitespace-nowrap rounded-m3-full text-label-lg transition-shadow",
        icon || loading ? "px-4" : "px-5",
        variant === "text" && "px-3",
        fullWidth && "w-full",
        BUTTON_VARIANTS[variant],
        "disabled:pointer-events-none disabled:bg-on-surface/10 disabled:text-on-surface/40 disabled:shadow-none disabled:border-on-surface/10",
        focusRing,
        className,
      )}
      {...rest}
    >
      {loading ? (
        <span
          aria-hidden
          className="size-[18px] animate-spin rounded-full border-2 border-current border-t-transparent"
        />
      ) : icon ? (
        <M3Icon name={icon} size={18} />
      ) : null}
      <span>{children}</span>
      {trailingIcon && !loading ? <M3Icon name={trailingIcon} size={18} /> : null}
    </button>
  );
}

export type M3IconButtonVariant =
  | "standard" | "filled" | "tonal" | "outlined" | "destructive";

const ICON_BUTTON_VARIANTS: Record<M3IconButtonVariant, { off: string; on: string }> = {
  standard: {
    off: "text-on-surface-variant hover:bg-on-surface-variant/8",
    on: "text-primary hover:bg-primary/8",
  },
  filled: {
    off: "bg-surface-container-highest text-primary hover:bg-[color-mix(in_srgb,var(--m3-primary)_8%,var(--m3-surface-container-highest))]",
    on: "bg-primary text-on-primary hover:bg-[color-mix(in_srgb,var(--m3-on-primary)_8%,var(--m3-primary))]",
  },
  tonal: {
    off: "bg-surface-container-highest text-on-surface-variant hover:bg-[color-mix(in_srgb,var(--m3-on-surface-variant)_8%,var(--m3-surface-container-highest))]",
    on: "bg-secondary-container text-on-secondary-container hover:bg-[color-mix(in_srgb,var(--m3-on-secondary-container)_8%,var(--m3-secondary-container))]",
  },
  outlined: {
    off: "border border-outline text-on-surface-variant hover:bg-on-surface-variant/8",
    on: "bg-inverse-surface text-inverse-on-surface border border-transparent",
  },
  destructive: {
    off: "bg-error-container text-on-error-container hover:bg-[color-mix(in_srgb,var(--m3-on-error-container)_8%,var(--m3-error-container))]",
    on: "bg-error text-on-error",
  },
};

export interface M3IconButtonProps
  extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children"> {
  icon: M3IconName;
  /** Required accessible name (icon-only control). */
  label: string;
  variant?: M3IconButtonVariant;
  /** Toggle state; omit for a plain action button. */
  selected?: boolean;
  badge?: number | string;
}

/** 48px touch target with a 40px visual container (Figma 30:53). */
export function M3IconButton({
  icon,
  label,
  variant = "standard",
  selected,
  badge,
  disabled,
  className,
  type = "button",
  ...rest
}: M3IconButtonProps) {
  const styles = ICON_BUTTON_VARIANTS[variant];
  return (
    <button
      type={type}
      disabled={disabled}
      aria-label={label}
      aria-pressed={selected}
      title={label}
      className={cx(
        "relative grid size-12 place-items-center rounded-m3-full",
        "disabled:pointer-events-none disabled:opacity-40",
        focusRing,
        className,
      )}
      {...rest}
    >
      <span
        className={cx(
          "grid size-10 place-items-center rounded-m3-full transition-colors",
          selected ? styles.on : styles.off,
        )}
      >
        <M3Icon name={icon} size={24} filled={!!selected} />
      </span>
      {badge !== undefined && (
        <span className="absolute end-1 top-1 grid min-h-4 min-w-4 place-items-center rounded-m3-full bg-error px-1 text-label-sm text-on-error">
          {badge}
        </span>
      )}
    </button>
  );
}

export type M3FabVariant = "primary" | "surface" | "secondary" | "tertiary";

const FAB_VARIANTS: Record<M3FabVariant, string> = {
  primary: "bg-primary-container text-on-primary-container",
  surface: "bg-surface-container-high text-primary",
  secondary: "bg-secondary-container text-on-secondary-container",
  tertiary: "bg-tertiary-container text-on-tertiary-container",
};

export interface M3FabProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon: M3IconName;
  label: string;
  variant?: M3FabVariant;
  /** Extended FAB: shows the label next to the icon (56px, radius 16). */
  extended?: boolean;
}

/** FAB — Figma 30:61: 56px, radius 16 (m3-lg), elevation 3 → 4 on hover. */
export function M3Fab({
  icon,
  label,
  variant = "primary",
  extended = false,
  className,
  type = "button",
  ...rest
}: M3FabProps) {
  return (
    <button
      type={type}
      aria-label={extended ? undefined : label}
      title={label}
      className={cx(
        "inline-flex h-14 items-center justify-center gap-3 rounded-m3-lg shadow-m3-3 transition-shadow hover:shadow-m3-4",
        extended ? "min-w-20 px-5" : "w-14",
        FAB_VARIANTS[variant],
        "disabled:pointer-events-none disabled:opacity-40",
        focusRing,
        className,
      )}
      {...rest}
    >
      <M3Icon name={icon} size={24} />
      {extended && <span className="text-label-lg">{label}</span>}
    </button>
  );
}

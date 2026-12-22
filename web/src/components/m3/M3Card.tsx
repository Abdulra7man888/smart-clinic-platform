"use client";

import type { ReactNode } from "react";
import { cx, focusRing } from "./utils";

/**
 * Cards — unified Figma M3 card styling.
 * Default "outlined" / "elevated" surfaces use crisp 16px (rounded-m3-lg)
 * surface-container-lowest with hairline outline-variant borders, matching
 * Figma's desktop & mobile screen compositions.
 */
export type M3CardVariant = "elevated" | "filled" | "outlined";

const VARIANTS: Record<M3CardVariant, string> = {
  elevated: "bg-surface-container-lowest border border-outline-variant/80 shadow-m3-1",
  filled: "bg-surface-container-low border border-outline-variant/60",
  outlined: "bg-surface-container-lowest border border-outline-variant",
};

export interface M3CardProps {
  variant?: M3CardVariant;
  /** Optional inline Figma section header (renders 16px title + aside). */
  title?: ReactNode;
  aside?: ReactNode;
  /** Makes the whole card a button (hover state layer + focus ring). */
  onClick?: () => void;
  ariaLabel?: string;
  className?: string;
  children: ReactNode;
}

export function M3Card({
  variant = "outlined",
  title,
  aside,
  onClick,
  ariaLabel,
  className,
  children,
}: M3CardProps) {
  const classes = cx(
    "min-w-0 max-w-full rounded-m3-lg text-on-surface",
    VARIANTS[variant],
    Boolean(title) && "p-4",
    onClick &&
      "block w-full text-start transition-colors hover:bg-surface-container-low hover:shadow-m3-1",
    onClick && focusRing,
    className,
  );
  const body = (
    <>
      {title && (
        <div className="mb-3.5 flex items-center justify-between gap-2">
          <h2 className="text-title-md text-on-surface">{title}</h2>
          {aside}
        </div>
      )}
      {children}
    </>
  );

  if (onClick) {
    return (
      <button type="button" aria-label={ariaLabel} onClick={onClick} className={classes}>
        {body}
      </button>
    );
  }
  return <section className={classes}>{body}</section>;
}

/** Standard card regions (16px padding rhythm from Figma 30:225). */
export function M3CardHeader({
  title, subtitle, trailing, className,
}: {
  title: ReactNode; subtitle?: ReactNode; trailing?: ReactNode; className?: string;
}) {
  return (
    <div className={cx("flex items-start gap-3 p-4 pb-0", className)}>
      <div className="min-w-0 flex-1">
        <div className="text-title-md text-on-surface">{title}</div>
        {subtitle && <div className="text-body-md text-on-surface-variant">{subtitle}</div>}
      </div>
      {trailing}
    </div>
  );
}

export function M3CardContent({ className, children }: { className?: string; children: ReactNode }) {
  return <div className={cx("p-4 text-body-md text-on-surface-variant", className)}>{children}</div>;
}

export function M3CardActions({ className, children }: { className?: string; children: ReactNode }) {
  return <div className={cx("flex items-center justify-end gap-2 p-3 pt-0", className)}>{children}</div>;
}

"use client";

import React from "react";
import { M3Button } from "@/components/m3/M3Button";
import { M3Card } from "@/components/m3/M3Card";
import { M3Badge } from "@/components/m3/M3DataDisplay";
import { M3TextField } from "@/components/m3/M3Input";
import { M3SafetyBanner } from "@/components/m3/M3SafetyBanner";
import { M3StateView } from "@/components/m3/M3StateView";

/**
 * Unified Material 3 adapter for legacy @/ui/primitives consumers.
 * Delegates every Button, Card, TextField, Banner, StatusBadge, and StateView
 * directly to @/components/m3 so all 63 screens share identical Figma M3
 * tokens, spacing, typography hierarchy, and Dark/RTL fidelity.
 */
export function Button({
  variant = "filled",
  children,
  ...props
}: React.ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: "filled" | "tonal" | "outlined" | "critical";
}) {
  return (
    <M3Button
      variant={variant === "critical" ? "destructive" : variant}
      {...props}
    >
      {children}
    </M3Button>
  );
}

export function Card({
  title,
  subtitle,
  children,
  style,
}: {
  title?: string;
  subtitle?: string;
  children: React.ReactNode;
  style?: React.CSSProperties;
}) {
  return (
    <M3Card variant="outlined" className="min-w-0 max-w-full p-4 @min-[640px]:p-5">
      <div className="min-w-0 max-w-full" style={style}>
        {title && (
          <header className="mb-3.5">
            <h2 className="text-title-md text-on-surface">{title}</h2>
            {subtitle && (
              <p className="mt-1 text-body-sm text-on-surface-variant">{subtitle}</p>
            )}
          </header>
        )}
        {children}
      </div>
    </M3Card>
  );
}

export function TextField({
  label,
  error,
  ...props
}: React.InputHTMLAttributes<HTMLInputElement> & {
  label: string;
  error?: string;
}) {
  return <M3TextField label={label} errorText={error} {...props} />;
}

export function Banner({
  tone = "info",
  children,
  action,
}: {
  tone?: "info" | "success" | "warning" | "critical";
  children: React.ReactNode;
  action?: React.ReactNode;
}) {
  return (
    <M3SafetyBanner
      variant={tone}
      title={children}
      action={action}
    />
  );
}

export function StatusBadge({
  label,
  tone = "neutral",
}: {
  label: string;
  tone?: "neutral" | "success" | "warning" | "critical";
}) {
  return (
    <M3Badge tone={tone === "critical" ? "error" : tone}>
      {label}
    </M3Badge>
  );
}

export function StateView({
  state,
  title,
  description,
  action,
}: {
  state: "loading" | "empty" | "error";
  title: string;
  description?: string;
  action?: React.ReactNode;
}) {
  return (
    <M3Card variant="outlined" className="p-4">
      <M3StateView
        variant={state}
        title={title}
        description={description}
        className="py-6"
      />
      {action && <div className="flex justify-center pb-3">{action}</div>}
    </M3Card>
  );
}

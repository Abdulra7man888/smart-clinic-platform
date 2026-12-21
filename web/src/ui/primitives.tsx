"use client";

import React from "react";
import { AlertTriangle, CheckCircle2, Info, ShieldAlert } from "lucide-react";

export function Button({
  variant = "filled",
  children,
  ...props
}: React.ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: "filled" | "tonal" | "outlined" | "critical";
}) {
  return (
    <button {...props} className={`m3-btn m3-btn-${variant} ${props.className ?? ""}`}>
      {children}
    </button>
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
    <section className="m3-card" style={style}>
      {title && (
        <header style={{ marginBottom: "1rem" }}>
          <h2 style={{ margin: 0, fontSize: "1.15rem", fontWeight: 700 }}>{title}</h2>
          {subtitle && (
            <p style={{ margin: "0.25rem 0 0", color: "var(--m3-on-surface-variant)", fontSize: "0.875rem" }}>
              {subtitle}
            </p>
          )}
        </header>
      )}
      {children}
    </section>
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
  return (
    <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
      <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>{label}</span>
      <input {...props} className={`m3-input ${props.className ?? ""}`} />
      {error && <span style={{ color: "var(--clinical-critical)", fontSize: "0.8rem" }}>{error}</span>}
    </label>
  );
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
  const styles: Record<string, React.CSSProperties> = {
    info: { background: "var(--m3-primary-container)", color: "var(--m3-on-primary-container)" },
    success: { background: "var(--clinical-success-container)", color: "var(--clinical-success)" },
    warning: { background: "var(--clinical-warning-container)", color: "var(--clinical-warning)" },
    critical: { background: "var(--clinical-critical-container)", color: "var(--clinical-critical)" },
  };
  const Icon =
    tone === "success"
      ? CheckCircle2
      : tone === "warning"
        ? AlertTriangle
        : tone === "critical"
          ? ShieldAlert
          : Info;

  return (
    <div className="m3-banner" style={styles[tone]} role={tone === "critical" ? "alert" : "status"}>
      <div style={{ display: "flex", alignItems: "center", gap: "0.6rem" }}>
        <Icon size={18} />
        <span>{children}</span>
      </div>
      {action}
    </div>
  );
}

export function StatusBadge({
  label,
  tone = "neutral",
}: {
  label: string;
  tone?: "neutral" | "success" | "warning" | "critical";
}) {
  const bg: Record<string, string> = {
    neutral: "var(--m3-secondary-container)",
    success: "var(--clinical-success-container)",
    warning: "var(--clinical-warning-container)",
    critical: "var(--clinical-critical-container)",
  };
  const fg: Record<string, string> = {
    neutral: "var(--m3-on-secondary-container)",
    success: "var(--clinical-success)",
    warning: "var(--clinical-warning)",
    critical: "var(--clinical-critical)",
  };
  return (
    <span
      style={{
        display: "inline-flex",
        alignItems: "center",
        padding: "0.2rem 0.65rem",
        borderRadius: "var(--m3-radius-full)",
        background: bg[tone],
        color: fg[tone],
        fontSize: "0.78rem",
        fontWeight: 600,
      }}
    >
      {label}
    </span>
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
    <div
      className="m3-card"
      style={{
        textAlign: "center",
        padding: "2.5rem 1.5rem",
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        gap: "0.6rem",
      }}
    >
      <strong style={{ fontSize: "1.05rem" }}>
        {state === "loading" ? "⏳ " : state === "error" ? "⚠️ " : "📭 "}
        {title}
      </strong>
      {description && (
        <p style={{ margin: 0, maxWidth: 480, color: "var(--m3-on-surface-variant)", fontSize: "0.9rem" }}>
          {description}
        </p>
      )}
      {action && <div style={{ marginTop: "0.5rem" }}>{action}</div>}
    </div>
  );
}

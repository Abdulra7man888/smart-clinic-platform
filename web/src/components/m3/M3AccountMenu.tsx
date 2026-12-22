"use client";
/**
 * Popover — Universal Account Menu — 1:1 Figma 63:1812 / 63:2574.
 * Opened from the single avatar icon in the top bar.
 * Centralizes Dark Mode, Doctor Lite Mode, mobile Clinic Branch switcher,
 * Settings & Preferences (which includes Notification Settings), and Sign Out.
 */
import { useEffect, useRef } from "react";
import { M3Icon } from "./M3Icon";
import { M3Switch } from "./M3Controls";
import { cx } from "./utils";

export interface M3AccountMenuProps {
  open: boolean;
  onClose: () => void;
  name: string;
  subtitle?: string;
  isDark: boolean;
  onToggleTheme: () => void;
  onAccount: () => void;
  onSignOut: () => void;
  locale: "en" | "ar";
  anchor?: "top" | "bottom";
  /** Doctor-only Full Mode <-> Lite Mode companion switch. */
  doctorMode?: "full" | "lite";
  onToggleDoctorMode?: () => void;
  /** Multi-branch clinic switcher for mobile accessibility. */
  clinics?: Array<{ id: string; label: string }>;
  activeClinicId?: string | null;
  onSelectClinic?: (id: string) => void;
  className?: string;
}

export function M3AccountMenu({
  open,
  onClose,
  name,
  subtitle,
  isDark,
  onToggleTheme,
  onAccount,
  onSignOut,
  locale,
  anchor = "top",
  doctorMode,
  onToggleDoctorMode,
  clinics,
  activeClinicId,
  onSelectClinic,
  className,
}: M3AccountMenuProps) {
  const ref = useRef<HTMLDivElement>(null);
  const ar = locale === "ar";

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    const onClick = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) onClose();
    };
    window.addEventListener("keydown", onKey);
    const id = window.setTimeout(() => window.addEventListener("mousedown", onClick), 0);
    return () => {
      window.clearTimeout(id);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("mousedown", onClick);
    };
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      ref={ref}
      role="menu"
      aria-label={ar ? "قائمة الحساب" : "Account menu"}
      className={cx(
        "fixed z-50 w-[min(320px,calc(100%-24px))] rounded-[24px] border border-outline-variant bg-surface-container-high p-5 shadow-m3-3 m3-animate-fade",
        anchor === "top" ? "end-3 top-16" : "bottom-20 start-3",
        className,
      )}
    >
      <p className="truncate text-title-md text-on-surface">{name}</p>
      {subtitle && (
        <p className="mt-0.5 truncate text-body-sm text-on-surface-variant">{subtitle}</p>
      )}

      <div className="mt-3.5 flex items-center justify-between gap-3">
        <span className="flex items-center gap-2 text-body-md text-on-surface">
          <M3Icon name="dark_mode" size={18} className="text-on-surface-variant" />
          {ar ? "الوضع الداكن" : "Dark Mode"}
        </span>
        <M3Switch
          checked={isDark}
          onChange={onToggleTheme}
          label=""
          className="min-h-0 w-auto py-0"
        />
      </div>

      {doctorMode && onToggleDoctorMode && (
        <div className="mt-2.5 flex items-center justify-between gap-3 border-t border-outline-variant/60 pt-2.5">
          <span className="flex items-center gap-2 text-body-md text-on-surface">
            <M3Icon name="dashboard" size={18} className="text-primary" />
            {ar ? "الوضع السريع (المرافق)" : "Lite Mode (Companion)"}
          </span>
          <M3Switch
            checked={doctorMode === "lite"}
            onChange={() => {
              onToggleDoctorMode();
              onClose();
            }}
            label=""
            className="min-h-0 w-auto py-0"
          />
        </div>
      )}

      {clinics && clinics.length > 1 && onSelectClinic && (
        <label className="mt-2.5 grid gap-1 border-t border-outline-variant/60 pt-2.5">
          <span className="text-label-sm uppercase tracking-[0.4px] text-on-surface-variant">
            {ar ? "فرع العيادة" : "Clinic Branch"}
          </span>
          <select
            value={activeClinicId ?? ""}
            onChange={(e) => {
              onSelectClinic(e.target.value);
              onClose();
            }}
            className="h-10 w-full rounded-m3-md border border-outline-variant bg-surface-container-lowest px-3 text-body-md text-on-surface outline-none"
          >
            {clinics.map((c) => (
              <option key={c.id} value={c.id}>
                {c.label}
              </option>
            ))}
          </select>
        </label>
      )}

      <div className="mt-4 flex flex-col gap-2">
        <button
          type="button"
          role="menuitem"
          onClick={() => {
            onClose();
            onAccount();
          }}
          className="flex h-10 w-full items-center justify-center gap-2 rounded-m3-full bg-secondary-container px-4 text-label-lg text-on-secondary-container transition-opacity hover:opacity-90"
        >
          <M3Icon name="settings" size={18} />
          <span>{ar ? "الإعدادات والتفضيلات" : "Settings & Preferences"}</span>
        </button>

        <button
          type="button"
          role="menuitem"
          onClick={() => {
            onClose();
            onSignOut();
          }}
          className="flex h-10 w-full items-center justify-center gap-2 rounded-m3-full border border-error bg-surface-container-lowest px-4 text-label-lg text-error transition-colors hover:bg-error-container/40"
        >
          <M3Icon name="logout" size={16} />
          <span>{ar ? "تسجيل الخروج" : "Sign Out"}</span>
        </button>
      </div>
    </div>
  );
}

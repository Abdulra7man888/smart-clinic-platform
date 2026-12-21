"use client";

import React, { useEffect, useState } from "react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import {
  Building2,
  Calendar,
  Globe,
  LogOut,
  Moon,
  ShieldAlert,
  Stethoscope,
  Sun,
  UserCircle,
  Users,
} from "lucide-react";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { useTheme } from "@/lib/theme";
import { Button, StatusBadge } from "./primitives";

interface NavItem {
  href: string;
  label: string;
  icon: React.ReactNode;
}

function navItemsForRole(role?: string, t?: (k: string) => string): NavItem[] {
  const tr = t ?? ((k: string) => k);
  switch (role) {
    case "Patient":
      return [
        { href: "/patient", label: tr("nav.patient"), icon: <UserCircle size={18} /> },
        { href: "/patient/doctors", label: "Find Doctors", icon: <Stethoscope size={18} /> },
        { href: "/patient/appointments", label: "My Appointments", icon: <Calendar size={18} /> },
        { href: "/patient/profile", label: "Health Profile", icon: <UserCircle size={18} /> },
        { href: "/patient/dependents", label: "Family & Dependents", icon: <Users size={18} /> },
        { href: "/account", label: tr("nav.account"), icon: <ShieldAlert size={18} /> },
      ];
    case "Doctor":
      return [
        { href: "/doctor", label: tr("nav.doctor"), icon: <Stethoscope size={18} /> },
        { href: "/doctor/schedule", label: "Schedule & Overrides", icon: <Calendar size={18} /> },
        { href: "/doctor/patients", label: "Patients (ReBAC)", icon: <Users size={18} /> },
        { href: "/doctor/credentials", label: "Profile & License", icon: <UserCircle size={18} /> },
        { href: "/forbidden", label: "Break-Glass Lookup", icon: <ShieldAlert size={18} /> },
        { href: "/account", label: tr("nav.account"), icon: <UserCircle size={18} /> },
      ];
    case "Receptionist":
      return [
        { href: "/reception", label: "Master Calendar", icon: <Calendar size={18} /> },
        { href: "/reception/book", label: "Assisted Booking", icon: <Stethoscope size={18} /> },
        { href: "/reception/waitlist", label: "Waitlist Queue", icon: <Users size={18} /> },
        { href: "/reception/register-patient", label: "Walk-In Registration", icon: <UserCircle size={18} /> },
        { href: "/account", label: tr("nav.account"), icon: <ShieldAlert size={18} /> },
      ];
    case "Admin":
      return [
        { href: "/admin/organization", label: "Clinics & Rooms", icon: <Building2 size={18} /> },
        { href: "/admin/doctor-verification", label: "Doctor Verification", icon: <Stethoscope size={18} /> },
        { href: "/admin/staff", label: "Staff & RBAC", icon: <Users size={18} /> },
        { href: "/admin/settings", label: "Compliance Settings", icon: <ShieldAlert size={18} /> },
        { href: "/account", label: tr("nav.account"), icon: <UserCircle size={18} /> },
      ];
    default:
      return [
        { href: "/login", label: tr("nav.signIn"), icon: <UserCircle size={18} /> },
        { href: "/signup", label: tr("nav.signUp"), icon: <Users size={18} /> },
        { href: "/forbidden", label: "403 / Break-Glass", icon: <ShieldAlert size={18} /> },
      ];
  }
}

export function AppShell({
  title,
  screenId,
  children,
}: {
  title: string;
  screenId?: string;
  children: React.ReactNode;
}) {
  const pathname = usePathname();
  const router = useRouter();
  const { user, activeClinicId, setActiveClinicId, activeBreakGlass, revokeBreakGlass, logout } =
    useAuth();
  const { t, toggleLocale } = useI18n();
  const { resolvedTheme, toggleTheme } = useTheme();
  const [remainingText, setRemainingText] = useState<string>("");

  useEffect(() => {
    if (!activeBreakGlass) {
      setRemainingText("");
      return;
    }
    const update = () => {
      const diffSec = Math.max(
        0,
        Math.floor((new Date(activeBreakGlass.expiresAt).getTime() - Date.now()) / 1000),
      );
      const mins = Math.floor(diffSec / 60);
      const secs = diffSec % 60;
      setRemainingText(`${mins}:${secs.toString().padStart(2, "0")}`);
    };
    update();
    const timer = window.setInterval(update, 1000);
    return () => window.clearInterval(timer);
  }, [activeBreakGlass]);

  const navItems = navItemsForRole(user?.role, t);

  return (
    <div className="m3-shell">
      <aside className="m3-nav-drawer">
        <div style={{ padding: "0.25rem 0.75rem 0.75rem" }}>
          <Link href="/" style={{ fontWeight: 800, fontSize: "1.05rem", color: "var(--m3-primary)" }}>
            {t("app.brand")}
          </Link>
          <div style={{ fontSize: "0.75rem", color: "var(--m3-on-surface-variant)", marginTop: "0.15rem" }}>
            {t("app.subtitle")}
          </div>
        </div>

        <nav style={{ display: "flex", flexDirection: "column", gap: "0.25rem", flex: 1 }}>
          {navItems.map((item) => (
            <Link
              key={item.href}
              href={item.href}
              className="m3-nav-item"
              data-active={pathname === item.href ? "true" : "false"}
            >
              {item.icon}
              <span>{item.label}</span>
            </Link>
          ))}
        </nav>

        {user && (
          <div style={{ padding: "0.75rem", borderTop: "1px solid var(--m3-outline-variant)" }}>
            <div style={{ fontWeight: 600, fontSize: "0.875rem" }}>{user.full_name}</div>
            <div style={{ fontSize: "0.75rem", color: "var(--m3-on-surface-variant)", marginBottom: "0.5rem" }}>
              {user.is_platform_admin ? "PlatformAdmin" : user.role}
            </div>
            <Button
              variant="outlined"
              style={{ width: "100%", padding: "0.45rem 0.75rem", fontSize: "0.82rem" }}
              onClick={async () => {
                await logout();
                router.push("/login");
              }}
            >
              <LogOut size={15} /> {t("nav.signOut")}
            </Button>
          </div>
        )}
      </aside>

      <div style={{ display: "flex", flexDirection: "column", minWidth: 0 }}>
        {activeBreakGlass && (
          <div
            style={{
              background: "var(--clinical-critical)",
              color: "#ffffff",
              padding: "0.6rem 1.25rem",
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: "0.75rem",
              fontSize: "0.875rem",
              fontWeight: 600,
            }}
            role="alert"
          >
            <div style={{ display: "flex", alignItems: "center", gap: "0.5rem" }}>
              <ShieldAlert size={18} />
              <span>
                {t("bg.banner")} ({remainingText})
              </span>
            </div>
            <Button
              variant="tonal"
              style={{ padding: "0.35rem 0.85rem", fontSize: "0.8rem" }}
              onClick={() => revokeBreakGlass()}
            >
              {t("bg.revokeBtn")}
            </Button>
          </div>
        )}

        <header className="m3-topbar">
          <div style={{ display: "flex", alignItems: "center", gap: "0.65rem" }}>
            {screenId && <StatusBadge label={screenId} />}
            <h1 style={{ margin: 0, fontSize: "1.1rem", fontWeight: 700 }}>{title}</h1>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: "0.5rem", flexWrap: "wrap" }}>
            {user?.clinic_ids && user.clinic_ids.length > 1 && (
              <select
                aria-label="Active Clinic Workspace"
                className="m3-input"
                style={{ width: "auto", padding: "0.35rem 0.65rem", fontSize: "0.82rem" }}
                value={activeClinicId ?? ""}
                onChange={(e) => setActiveClinicId(e.target.value || null)}
              >
                {user.clinic_ids.map((cid, idx) => (
                  <option key={cid} value={cid}>
                    Clinic #{idx + 1} ({cid.slice(0, 8)})
                  </option>
                ))}
              </select>
            )}

            <Button
              variant="tonal"
              style={{ padding: "0.4rem 0.8rem", fontSize: "0.82rem" }}
              onClick={toggleLocale}
            >
              <Globe size={15} /> {t("common.language")}
            </Button>

            <Button
              variant="outlined"
              style={{ padding: "0.4rem 0.75rem", fontSize: "0.82rem" }}
              onClick={toggleTheme}
              aria-label="Toggle Light/Dark theme"
            >
              {resolvedTheme === "dark" ? <Sun size={15} /> : <Moon size={15} />}
            </Button>
          </div>
        </header>

        <main className="m3-content">{children}</main>
      </div>
    </div>
  );
}

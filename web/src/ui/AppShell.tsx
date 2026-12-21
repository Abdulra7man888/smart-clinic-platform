"use client";

import React, { useEffect, useState } from "react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import {
  Building2,
  Calendar,
  CreditCard,
  DoorOpen,
  Globe,
  HeartPulse,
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
        { href: "/patient/doctors", label: tr("nav.patientDoctors"), icon: <Stethoscope size={18} /> },
        { href: "/patient/appointments", label: tr("nav.patientAppointments"), icon: <Calendar size={18} /> },
        { href: "/patient/profile", label: tr("nav.patientProfile"), icon: <HeartPulse size={18} /> },
        { href: "/patient/dependents", label: tr("nav.patientDependents"), icon: <Users size={18} /> },
        { href: "/account", label: tr("nav.account"), icon: <ShieldAlert size={18} /> },
      ];
    case "Doctor":
      return [
        { href: "/doctor", label: tr("nav.doctor"), icon: <Stethoscope size={18} /> },
        { href: "/doctor/schedule", label: tr("nav.doctorSchedule"), icon: <Calendar size={18} /> },
        { href: "/doctor/patients", label: tr("nav.doctorPatients"), icon: <Users size={18} /> },
        { href: "/doctor/credentials", label: tr("nav.doctorCredentials"), icon: <UserCircle size={18} /> },
        { href: "/forbidden", label: tr("nav.doctorBreakGlass"), icon: <ShieldAlert size={18} /> },
        { href: "/account", label: tr("nav.account"), icon: <UserCircle size={18} /> },
      ];
    case "Nurse":
      return [
        { href: "/nurse", label: tr("nav.nurseTriage"), icon: <HeartPulse size={18} /> },
        { href: "/nurse/care-tasks", label: tr("nav.nurseCareTasks"), icon: <Calendar size={18} /> },
        { href: "/forbidden", label: tr("nav.doctorBreakGlass"), icon: <ShieldAlert size={18} /> },
        { href: "/account", label: tr("nav.account"), icon: <UserCircle size={18} /> },
      ];
    case "Receptionist":
      return [
        { href: "/reception", label: tr("nav.reception"), icon: <Calendar size={18} /> },
        { href: "/reception/book", label: tr("nav.receptionBook"), icon: <Stethoscope size={18} /> },
        { href: "/reception/rooms", label: tr("nav.receptionRooms"), icon: <DoorOpen size={18} /> },
        { href: "/reception/waitlist", label: tr("nav.receptionWaitlist"), icon: <Users size={18} /> },
        { href: "/reception/register-patient", label: tr("nav.receptionWalkIn"), icon: <UserCircle size={18} /> },
        { href: "/account", label: tr("nav.account"), icon: <ShieldAlert size={18} /> },
      ];
    case "BillingSpecialist":
      return [
        { href: "/billing", label: tr("nav.billing"), icon: <CreditCard size={18} /> },
        { href: "/billing/refunds", label: tr("nav.billingRefunds"), icon: <Calendar size={18} /> },
        { href: "/billing/pricing", label: tr("nav.billingPricing"), icon: <Building2 size={18} /> },
        { href: "/account", label: tr("nav.account"), icon: <UserCircle size={18} /> },
      ];
    case "Admin":
      return [
        { href: "/admin/organization", label: tr("nav.adminOrg"), icon: <Building2 size={18} /> },
        { href: "/admin/doctor-verification", label: tr("nav.adminVerification"), icon: <Stethoscope size={18} /> },
        { href: "/admin/staff", label: tr("nav.adminStaff"), icon: <Users size={18} /> },
        { href: "/admin/settings", label: tr("nav.adminSettings"), icon: <ShieldAlert size={18} /> },
        { href: "/account", label: tr("nav.account"), icon: <UserCircle size={18} /> },
      ];
    default:
      return [
        { href: "/login", label: tr("nav.signIn"), icon: <UserCircle size={18} /> },
        { href: "/signup", label: tr("nav.signUp"), icon: <Users size={18} /> },
        { href: "/forbidden", label: tr("nav.forbidden"), icon: <ShieldAlert size={18} /> },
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
        <div style={{ paddingBlock: "0.25rem 0.75rem", paddingInline: "0.75rem" }}>
          <Link href="/" style={{ fontWeight: 800, fontSize: "1.05rem", color: "var(--m3-primary)" }}>
            {t("app.brand")}
          </Link>
          <div style={{ fontSize: "0.75rem", color: "var(--m3-on-surface-variant)", marginBlockStart: "0.15rem" }}>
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
            <div style={{ fontSize: "0.75rem", color: "var(--m3-on-surface-variant)", marginBlockEnd: "0.5rem" }}>
              {user.is_platform_admin ? "PlatformAdmin" : user.role}
            </div>
            <Button
              variant="outlined"
              style={{ width: "100%", paddingBlock: "0.45rem", paddingInline: "0.75rem", fontSize: "0.82rem" }}
              onClick={async () => {
                await logout();
                router.push("/login");
              }}
            >
              <LogOut size={15} className="rtl-flip" /> {t("nav.signOut")}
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
              paddingBlock: "0.6rem",
              paddingInline: "1.25rem",
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: "0.75rem",
              fontSize: "0.875rem",
              fontWeight: 600,
            }}
            role="alert"
          >
            <div className="m3-inline-cluster">
              <ShieldAlert size={18} />
              <span>
                {t("bg.banner")} ({remainingText})
              </span>
            </div>
            <Button
              variant="tonal"
              style={{ paddingBlock: "0.35rem", paddingInline: "0.85rem", fontSize: "0.8rem" }}
              onClick={() => revokeBreakGlass()}
            >
              {t("bg.revokeBtn")}
            </Button>
          </div>
        )}

        <header className="m3-topbar">
          <div className="m3-inline-cluster">
            {screenId && <StatusBadge label={screenId} />}
            <h1 style={{ margin: 0, fontSize: "1.1rem", fontWeight: 700 }}>{title}</h1>
          </div>

          <div className="m3-inline-cluster">
            {user?.clinic_ids && user.clinic_ids.length > 1 && (
              <select
                aria-label={t("nav.activeClinic")}
                className="m3-input"
                style={{ width: "auto", paddingBlock: "0.35rem", paddingInline: "0.65rem", fontSize: "0.82rem" }}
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
              style={{ paddingBlock: "0.4rem", paddingInline: "0.8rem", fontSize: "0.82rem" }}
              onClick={toggleLocale}
            >
              <Globe size={15} /> {t("common.language")}
            </Button>

            <Button
              variant="outlined"
              style={{ paddingBlock: "0.4rem", paddingInline: "0.75rem", fontSize: "0.82rem" }}
              onClick={toggleTheme}
              aria-label={t("common.toggleTheme")}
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

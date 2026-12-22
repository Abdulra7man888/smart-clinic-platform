"use client";

import { useState, type ReactNode } from "react";
import { useRouter } from "next/navigation";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { useTheme } from "@/lib/theme";
import { DOCTOR_LITE_NAV_IDS, useWorkspaceMode } from "@/lib/workspace-mode";
import { M3AccountMenu } from "./M3AccountMenu";
import { M3Button, M3Fab, M3IconButton } from "./M3Button";
import { M3Row } from "./M3DataDisplay";
import { M3Icon } from "./M3Icon";
import {
  M3_PORTAL_LABELS,
  M3_ROLE_NAV,
  m3BarItemsForRole,
  m3NavItemsForRole,
  m3RailItemsForRole,
  type M3Role,
} from "./M3NavConfig";
import {
  M3NavigationBar, M3NavigationDrawer, M3NavigationRail, M3TopAppBar,
  type M3NavItem,
} from "./M3Navigation";
import { M3SideSheet } from "./M3Overlays";
import { M3SafetyBanner } from "./M3SafetyBanner";
import { M3StateView } from "./M3StateView";
import { cx } from "./utils";

export { M3_ROLE_NAV, m3BarItemsForRole, m3NavItemsForRole, m3RailItemsForRole, type M3Role };

export interface M3AppShellProps {
  children: ReactNode;
  title?: ReactNode;
  subtitle?: ReactNode;
  /** Pill next to page title (e.g. "Sara (Me) ▾" in Figma 67:2233). */
  titleAccessory?: ReactNode;
  /** Optional contextual pill in top bar right (e.g. "Message Visit" on SCR-010). */
  topAction?: ReactNode;
  activePath?: string;
  navItems?: M3NavItem[];
  onNavigate?: (id: string, item: M3NavItem) => void;
  clinicName?: string;
  clinicLabels?: Record<string, string>;
  userFooterSubtitle?: string;
  userFooterTone?: "default" | "critical" | "primary";
  onNotifications?: () => void;
  notificationBadge?: number;
  fab?: { label: string; onClick?: () => void };
  className?: string;
}

function isCorruptedText(value?: string | null): boolean {
  if (!value) return true;
  const trimmed = value.trim();
  if (!trimmed) return true;
  return /\?{2,}|^\?+$|\uFFFD/.test(trimmed);
}

function resolveDisplayName(fullName?: string | null, fullNameAr?: string | null, ar = false): string | undefined {
  if (ar && fullNameAr && !isCorruptedText(fullNameAr)) return fullNameAr.trim();
  if (fullName && !isCorruptedText(fullName)) return fullName.trim();
  return undefined;
}

function getInitials(primary?: string, fallback?: string): string {
  const source = !isCorruptedText(primary) ? primary : !isCorruptedText(fallback) ? fallback : undefined;
  if (!source) return "U";
  const cleaned = source
    .replace(/^(Dr\.?|د\.?)\s+/i, "")
    .replace(/[?\uFFFD]/g, "")
    .trim();
  const letters = cleaned
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((w) => Array.from(w)[0]?.toUpperCase() ?? "")
    .join("");
  return letters || "U";
}

const DEFAULT_NOTIFICATIONS = [
  { id: "n1", en: "Appointment reminder — Today 10:30 AM", ar: "تذكير بالموعد — اليوم ١٠:٣٠ ص" },
  { id: "n2", en: "Prescription verified & ready", ar: "تم اعتماد الوصفة الطبية" },
  { id: "n3", en: "New lab result ready for review", ar: "نتيجة تحليل جديدة جاهزة للمراجعة" },
];

export function M3AppShell({
  children, title, subtitle, titleAccessory, topAction, activePath, navItems,
  onNavigate, clinicName = "Al-Shifa", clinicLabels, userFooterSubtitle,
  userFooterTone = "default", onNotifications, notificationBadge, fab, className,
}: M3AppShellProps) {
  const router = useRouter();
  const {
    user, isHydrating, activeClinicId, activeBreakGlass,
    setActiveClinicId, logout, revokeBreakGlass, workspaceHomeForRole,
  } = useAuth();
  const { resolvedTheme, toggleTheme } = useTheme();
  const { locale, toggleLocale } = useI18n();
  const { doctorMode, toggleDoctorMode, statePreview, setStatePreview } = useWorkspaceMode();
  const ar = locale === "ar";

  const role: M3Role = user?.role ?? "Patient";
  const isDoctor = role === "Doctor";
  const isDoctorLite = isDoctor && doctorMode === "lite";

  const fullItems: M3NavItem[] =
    navItems ??
    m3NavItemsForRole(role, locale).map((item, i) =>
      i === 0 ? { ...item, href: item.href ?? workspaceHomeForRole(role) } : item,
    );
  const items = isDoctorLite
    ? fullItems.filter((item) => DOCTOR_LITE_NAV_IDS.has(item.id))
    : fullItems;
  const railItems: M3NavItem[] = isDoctorLite
    ? items
    : navItems
      ? navItems.slice(0, 6)
      : m3RailItemsForRole(role, locale);
  const barItems: M3NavItem[] = isDoctorLite
    ? items.slice(0, 4)
    : navItems
      ? navItems.slice(0, 5)
      : m3BarItemsForRole(role, locale);

  const pathMatch = activePath
    ? [...fullItems]
        .sort((a, b) => (b.href?.length ?? 0) - (a.href?.length ?? 0))
        .find((i) => i.href && activePath.startsWith(i.href)) ??
      fullItems.find((i) => activePath.includes(i.id))
    : undefined;
  const [selected, setSelected] = useState<string | undefined>(undefined);
  const [menuOpen, setMenuOpen] = useState<"top" | "bottom" | null>(null);
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);
  const [notificationsOpen, setNotificationsOpen] = useState(false);
  const [notifications, setNotifications] = useState(DEFAULT_NOTIFICATIONS);
  const active = pathMatch?.id ?? selected ?? items[0]?.id ?? "";

  const select = (id: string) => {
    const item =
      items.find((i) => i.id === id) ??
      railItems.find((i) => i.id === id) ??
      barItems.find((i) => i.id === id);
    setSelected(id);
    setMobileMenuOpen(false);
    if (item && onNavigate) onNavigate(id, item);
    else if (item?.href) router.push(item.href);
  };

  const displayName = user
    ? resolveDisplayName(user.full_name, user.full_name_ar, ar)
    : undefined;
  const initials = getInitials(displayName, user?.full_name);
  const clinicIds = user?.clinic_ids ?? [];
  const unreadCount = notificationBadge ?? notifications.length;

  const clinicSwitcher =
    clinicIds.length > 1 ? (
      <label className="hidden items-center @min-[640px]:flex">
        <span className="sr-only">{ar ? "تبديل العيادة" : "Switch clinic"}</span>
        <select
          value={activeClinicId ?? ""}
          onChange={(e) => setActiveClinicId(e.target.value || null)}
          className="h-9 max-w-[180px] rounded-m3-full bg-surface-container-high px-3 text-label-md text-on-surface outline-none"
        >
          {clinicIds.map((id) => (
            <option key={id} value={id}>
              {clinicLabels?.[id] ?? id}
            </option>
          ))}
        </select>
      </label>
    ) : null;

  const showMobileDrawer = !isDoctorLite && role !== "Patient" && items.length > barItems.length;

  const actions = (
    <>
      {topAction}
      {isDoctor && (
        <M3Button
          variant="tonal"
          onClick={() => {
            toggleDoctorMode();
            router.push("/doctor");
          }}
          className="h-9 shrink-0 whitespace-nowrap px-3 text-label-md"
        >
          {isDoctorLite
            ? ar
              ? "الوضع الكامل"
              : "Full Mode"
            : ar
              ? "الوضع السريع"
              : "Lite Mode"}
        </M3Button>
      )}
      <button
        type="button"
        onClick={toggleLocale}
        className="flex h-9 items-center gap-1.5 rounded-m3-full bg-surface-container-high px-2.5 text-label-md text-on-surface transition-colors hover:bg-surface-container-highest @min-[640px]:px-3"
        aria-label={ar ? "Switch to English" : "التبديل إلى العربية"}
      >
        <M3Icon name="language" size={16} className="text-primary" />
        <span className="hidden @min-[640px]:inline">EN | العربية</span>
        <span className="@min-[640px]:hidden">{ar ? "EN" : "ع"}</span>
      </button>
      <button
        type="button"
        onClick={onNotifications ?? (() => setNotificationsOpen(true))}
        aria-label={ar ? "الإشعارات" : "Notifications"}
        className="flex h-9 items-center gap-1 rounded-m3-full bg-surface-container-high px-2.5 text-label-md text-on-surface transition-colors hover:bg-surface-container-highest"
      >
        <M3Icon name="notifications" size={16} className="text-on-surface" />
        {unreadCount > 0 && <span>{unreadCount}</span>}
      </button>
      {user && (
        <button
          type="button"
          onClick={() => setMenuOpen((m) => (m === "top" ? null : "top"))}
          aria-label={ar ? "قائمة الحساب" : "Account menu"}
          aria-expanded={menuOpen === "top"}
          title={displayName}
          className="grid size-9 shrink-0 place-items-center rounded-m3-full bg-primary-container text-label-lg text-on-primary-container transition-opacity hover:opacity-90"
        >
          <span aria-hidden="true">{initials}</span>
          <span className="sr-only">{displayName}</span>
        </button>
      )}
    </>
  );

  return (
    <div className={cx("relative flex min-h-dvh min-w-0 max-w-full overflow-x-clip bg-surface text-on-surface", className)}>
      <div className="sticky top-0 hidden h-dvh shrink-0 @min-[1024px]:block">
        <M3NavigationDrawer
          items={items}
          activeId={active}
          onSelect={select}
          clinicName={ar ? "عيادات الشفاء" : clinicName}
          portalLabel={
            isDoctorLite
              ? ar
                ? "مرافق الطبيب (سريع)"
                : "Doctor Lite Mode"
              : M3_PORTAL_LABELS[role][ar ? 1 : 0]
          }
        />
      </div>

      <div className="sticky top-0 hidden h-dvh shrink-0 @min-[768px]:block @min-[1024px]:hidden">
        <M3NavigationRail
          items={railItems}
          activeId={active}
          onSelect={select}
          onOpenDrawer={items.length > railItems.length ? () => setMobileMenuOpen(true) : undefined}
          openDrawerLabel={ar ? "جميع الأقسام" : "All workspace sections"}
          header={fab ? <M3Fab icon="add" label={fab.label} onClick={fab.onClick} /> : undefined}
        />
      </div>

      <div className="flex min-w-0 flex-1 flex-col">
        <M3TopAppBar
          leading={
            showMobileDrawer ? (
              <span className="@min-[768px]:hidden">
                <M3IconButton
                  icon="menu"
                  label={ar ? "القائمة" : "Menu"}
                  onClick={() => setMobileMenuOpen(true)}
                />
              </span>
            ) : (
              <span className="grid size-9 shrink-0 place-items-center rounded-m3-md bg-primary text-on-primary @min-[768px]:hidden">
                <M3Icon name="add" size={18} />
              </span>
            )
          }
          title={title ?? clinicName}
          subtitle={subtitle}
          titleAccessory={
            titleAccessory || clinicSwitcher ? (
              <div className="flex items-center gap-2">
                {titleAccessory}
                {clinicSwitcher}
              </div>
            ) : undefined
          }
          actions={actions}
        />

        {activeBreakGlass && (
          <div className="px-4 pt-3 @min-[1024px]:px-6">
            <M3SafetyBanner
              variant="breakGlass"
              title={ar ? "وصول الطوارئ (Break-Glass) مفعّل" : "Break-Glass access active"}
              description={`Patient ${activeBreakGlass.patientId} · expires ${activeBreakGlass.expiresAt}`}
              action={
                <M3Button variant="tonal" onClick={() => void revokeBreakGlass()}>
                  {ar ? "إلغاء" : "Revoke"}
                </M3Button>
              }
            />
          </div>
        )}

        <main className="mx-auto w-full min-w-0 max-w-[1200px] flex-1 overflow-x-clip px-4 pb-24 pt-4 @min-[768px]:pb-8 @min-[768px]:pt-5 @min-[1024px]:px-6">
          <h1 className="mb-3 truncate text-title-lg font-medium text-on-surface @min-[768px]:hidden">
            {title ?? clinicName}
          </h1>
          {statePreview ? (
            <M3StateView
              variant={statePreview}
              actionLabel={ar ? "العودة للشاشة" : "Return to live screen"}
              onAction={() => setStatePreview("")}
            />
          ) : isHydrating ? (
            <p role="status" className="py-12 text-center text-body-md text-on-surface-variant">
              {ar ? "جارٍ التحميل…" : "Loading…"}
            </p>
          ) : (
            <div className="m3-animate-fade min-w-0 max-w-full">{children}</div>
          )}
        </main>

        <div className="sticky bottom-0 z-30 @min-[768px]:hidden">
          <M3NavigationBar items={barItems} activeId={active} onSelect={select} />
        </div>
      </div>

      {user && (
        <M3AccountMenu
          open={menuOpen !== null}
          anchor={menuOpen ?? "top"}
          onClose={() => setMenuOpen(null)}
          name={displayName ?? user.email ?? "User"}
          subtitle={userFooterSubtitle ?? user.role}
          isDark={resolvedTheme === "dark"}
          onToggleTheme={toggleTheme}
          doctorMode={isDoctor ? doctorMode : undefined}
          onToggleDoctorMode={
            isDoctor
              ? () => {
                  toggleDoctorMode();
                  router.push("/doctor");
                }
              : undefined
          }
          onAccount={() => router.push("/account")}
          clinics={
            clinicIds.length > 1
              ? clinicIds.map((id) => ({ id, label: clinicLabels?.[id] ?? id }))
              : undefined
          }
          activeClinicId={activeClinicId}
          onSelectClinic={(id) => setActiveClinicId(id || null)}
          onSignOut={() => {
            void logout().then(() => router.push("/login"));
          }}
          locale={locale}
        />
      )}

      <M3SideSheet
        open={notificationsOpen}
        onClose={() => setNotificationsOpen(false)}
        title={ar ? "الإشعارات" : "Notifications"}
        closeLabel={ar ? "إغلاق" : "Close"}
      >
        <div className="grid gap-2.5">
          <p role="status" className="text-body-sm text-on-surface-variant">
            {notifications.length
              ? ar
                ? `${notifications.length} إشعارات غير مقروءة`
                : `${notifications.length} unread`
              : ar
                ? "لا توجد إشعارات جديدة."
                : "You're all caught up."}
          </p>
          {notifications.map((item) => (
            <M3Row
              key={item.id}
              icon="notifications"
              title={ar ? item.ar : item.en}
              actions={
                <M3Button
                  variant="text"
                  onClick={() => setNotifications((prev) => prev.filter((n) => n.id !== item.id))}
                >
                  {ar ? "تمييز كمقروء" : "Mark read"}
                </M3Button>
              }
            />
          ))}
          {notifications.length > 1 && (
            <M3Button variant="tonal" onClick={() => setNotifications([])}>
              {ar ? "تمييز الكل كمقروء" : "Mark all as read"}
            </M3Button>
          )}
        </div>
      </M3SideSheet>

      <M3SideSheet
        open={mobileMenuOpen}
        onClose={() => setMobileMenuOpen(false)}
        side="start"
        title={M3_PORTAL_LABELS[role][ar ? 1 : 0]}
        closeLabel={ar ? "إغلاق" : "Close"}
      >
        <div className="flex flex-col gap-1">
          {items.map((item) => {
            const isActive = item.id === active;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => select(item.id)}
                className={cx(
                  "flex h-12 items-center gap-3 rounded-m3-full px-4 text-start text-label-lg transition-colors",
                  isActive
                    ? "bg-secondary-container text-on-secondary-container"
                    : "text-on-surface-variant hover:bg-surface-container-high",
                )}
              >
                <M3Icon name={item.icon} size={20} filled={isActive} />
                <span className="flex-1 truncate">{item.label}</span>
              </button>
            );
          })}
        </div>
      </M3SideSheet>

      {fab && (
        <div className="fixed bottom-24 end-4 z-40 @min-[768px]:hidden">
          <M3Fab icon="add" label={fab.label} extended onClick={fab.onClick} />
        </div>
      )}
    </div>
  );
}

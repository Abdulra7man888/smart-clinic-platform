"use client";

import type { ReactNode } from "react";
import { M3Icon, type M3IconName } from "./M3Icon";
import { cx, focusRing } from "./utils";

/**
 * Navigation — Figma §31:67: Top App Bar 31:116 (64px), Navigation Bar
 * 31:208 (80px, floating pill dock on surface-bright, 64×32 indicator),
 * Navigation Rail 31:270 (80px), Navigation Drawer 31:648 (260px,
 * surface-container-low, 48px pill items, clinic header + user footer).
 */
export interface M3NavItem {
  id: string;
  label: string;
  icon: M3IconName;
  badge?: number | string;
  href?: string;
}

export interface M3TopAppBarProps {
  title: ReactNode;
  subtitle?: ReactNode;
  titleAccessory?: ReactNode;
  leading?: ReactNode;
  actions?: ReactNode;
  /** surface (default) or surface-container scrolled state. */
  scrolled?: boolean;
  className?: string;
}

export function M3TopAppBar({
  title, subtitle, titleAccessory, leading, actions, scrolled, className,
}: M3TopAppBarProps) {
  return (
    <header
      className={cx(
        "sticky top-0 z-40 flex h-16 min-w-0 items-center gap-2 border-b border-outline-variant px-3 transition-colors @min-[1024px]:px-6",
        scrolled ? "bg-surface-container shadow-m3-1" : "bg-surface",
        className,
      )}
    >
      {leading}
      <div className="flex min-w-0 flex-1 items-center gap-3">
        <div className="hidden min-w-0 @min-[768px]:block">
          <h1 className="truncate text-title-lg text-on-surface">{title}</h1>
          {subtitle && (
            <p className="truncate text-body-sm text-on-surface-variant">{subtitle}</p>
          )}
        </div>
        {titleAccessory}
      </div>
      <div className="flex shrink-0 items-center gap-2">{actions}</div>
    </header>
  );
}

function NavBadge({ badge }: { badge?: number | string }) {
  if (badge === undefined) return null;
  return (
    <span className="absolute -end-3 -top-1 grid min-h-4 min-w-4 place-items-center rounded-m3-full bg-error px-1 text-label-sm text-on-error">
      {badge}
    </span>
  );
}

export interface M3NavigationBarProps {
  items: M3NavItem[];
  activeId: string;
  onSelect?: (id: string) => void;
  ariaLabel?: string;
  className?: string;
}

/** Mobile bottom bar: 80px zone with floating pill dock (Figma 31:208). */
export function M3NavigationBar({
  items, activeId, onSelect, ariaLabel = "Primary", className,
}: M3NavigationBarProps) {
  return (
    <nav aria-label={ariaLabel} className={cx("h-20 px-3.5 py-1.5", className)}>
      <div className="flex h-full items-center justify-between rounded-m3-full bg-surface-bright px-2 py-1.5 shadow-m3-3">
        {items.map((item) => {
          const active = item.id === activeId;
          return (
            <button
              key={item.id}
              type="button"
              aria-current={active ? "page" : undefined}
              onClick={() => onSelect?.(item.id)}
              className={cx(
                "flex min-w-0 flex-1 flex-col items-center justify-center gap-1 rounded-m3-full",
                focusRing,
              )}
            >
              <span
                className={cx(
                  "relative grid h-8 w-16 place-items-center rounded-m3-full transition-colors",
                  active
                    ? "bg-secondary-container text-on-secondary-container"
                    : "text-on-surface-variant hover:bg-on-surface-variant/8",
                )}
              >
                <span className="relative">
                  <M3Icon name={item.icon} size={20} filled={active} />
                  <NavBadge badge={item.badge} />
                </span>
              </span>
              <span
                className={cx(
                  "max-w-full truncate text-label-md",
                  active ? "text-on-surface" : "text-on-surface-variant",
                )}
              >
                {item.label}
              </span>
            </button>
          );
        })}
      </div>
    </nav>
  );
}

export interface M3NavigationRailProps extends M3NavigationBarProps {
  header?: ReactNode;
  footer?: ReactNode;
  /** Optional button to open full drawer when role has more screens than rail slots. */
  onOpenDrawer?: () => void;
  openDrawerLabel?: string;
}

/** Tablet rail: 80px, 56×32 indicator (Figma 31:270). */
export function M3NavigationRail({
  items, activeId, onSelect, ariaLabel = "Primary", header, footer,
  onOpenDrawer, openDrawerLabel = "All sections", className,
}: M3NavigationRailProps) {
  return (
    <nav
      aria-label={ariaLabel}
      className={cx(
        "flex h-full w-20 flex-col items-center gap-3 overflow-y-auto border-e border-outline-variant bg-surface-container py-4",
        className,
      )}
    >
      {onOpenDrawer && (
        <button
          type="button"
          onClick={onOpenDrawer}
          aria-label={openDrawerLabel}
          title={openDrawerLabel}
          className={cx(
            "grid size-12 shrink-0 place-items-center rounded-m3-full text-on-surface-variant transition-colors hover:bg-on-surface-variant/8",
            focusRing,
          )}
        >
          <M3Icon name="menu" size={22} />
        </button>
      )}
      {header}
      <div className="flex flex-1 flex-col items-center gap-3">
        {items.map((item) => {
          const active = item.id === activeId;
          return (
            <button
              key={item.id}
              type="button"
              aria-current={active ? "page" : undefined}
              onClick={() => onSelect?.(item.id)}
              className={cx("flex w-16 flex-col items-center gap-1 rounded-m3-full", focusRing)}
            >
              <span
                className={cx(
                  "grid h-8 w-14 place-items-center rounded-m3-full transition-colors",
                  active
                    ? "bg-secondary-container text-on-secondary-container"
                    : "text-on-surface-variant hover:bg-on-surface-variant/8",
                )}
              >
                <span className="relative">
                  <M3Icon name={item.icon} size={20} filled={active} />
                  <NavBadge badge={item.badge} />
                </span>
              </span>
              <span
                className={cx(
                  "max-w-full truncate text-label-sm",
                  active ? "text-on-surface" : "text-on-surface-variant",
                )}
              >
                {item.label}
              </span>
            </button>
          );
        })}
      </div>
      {footer}
    </nav>
  );
}

export interface M3NavigationDrawerProps extends M3NavigationBarProps {
  clinicName: string;
  portalLabel: string;
  userName?: string;
  userRole?: string;
  userSubtitleTone?: "default" | "critical" | "primary";
  userInitials?: string;
  avatarUrl?: string | null;
  onAccountClick?: () => void;
  sections?: Array<{ label?: string; items: M3NavItem[] }>;
  footer?: ReactNode;
}

/** Desktop role drawer: 260px, surface-container-low, Figma 31:648. */
export function M3NavigationDrawer({
  items, sections, activeId, onSelect, ariaLabel = "Primary",
  clinicName, portalLabel, userName, userRole, userSubtitleTone = "default",
  userInitials, avatarUrl, onAccountClick, footer, className,
}: M3NavigationDrawerProps) {
  const groups = sections ?? [{ items }];
  return (
    <nav
      aria-label={ariaLabel}
      className={cx(
        "flex h-full w-[260px] flex-col justify-between overflow-y-auto rounded-e-m3-lg border-e border-outline-variant bg-surface-container-low px-3 py-5",
        className,
      )}
    >
      <div className="flex flex-col gap-1.5">
        <div className="flex items-center gap-2.5 px-3 pb-3.5">
          <span className="grid size-9 shrink-0 place-items-center rounded-m3-md bg-primary text-on-primary">
            <M3Icon name="add" size={20} weight={600} />
          </span>
          <span className="min-w-0">
            <span className="block truncate text-title-md text-on-surface">{clinicName}</span>
            <span className="block truncate text-label-sm text-primary">{portalLabel}</span>
          </span>
        </div>
        {groups.map((group, gi) => (
          <div key={gi} className="flex flex-col gap-1.5">
            {group.label && (
              <p className="px-4 pb-1 pt-3 text-label-md text-on-surface-variant">
                {group.label}
              </p>
            )}
            {group.items.map((item) => {
              const active = item.id === activeId;
              return (
                <button
                  key={item.id}
                  type="button"
                  aria-current={active ? "page" : undefined}
                  onClick={() => onSelect?.(item.id)}
                  className={cx(
                    "flex h-12 items-center gap-3 rounded-m3-full px-4 text-start text-label-lg transition-colors",
                    active
                      ? "bg-secondary-container text-on-secondary-container"
                      : "text-on-surface-variant hover:bg-on-surface-variant/8",
                    focusRing,
                  )}
                >
                  <M3Icon name={item.icon} size={20} filled={active} />
                  <span className="flex-1 truncate">{item.label}</span>
                  {item.badge !== undefined && (
                    <span
                      className={cx(
                        "text-label-sm",
                        active ? "text-on-secondary-container" : "text-on-surface-variant",
                      )}
                    >
                      {item.badge}
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        ))}
      </div>
      {(footer || userName) && (
        <div className="mt-4 pt-2">
          {footer}
          {userName && (
            <button
              type="button"
              onClick={onAccountClick}
              className={cx(
                "flex w-full items-center gap-3 rounded-m3-md bg-surface-container px-3 py-2.5 text-start transition-colors hover:bg-surface-container-high",
                focusRing,
              )}
            >
              {avatarUrl ? (
                // eslint-disable-next-line @next/next/no-img-element
                <img src={avatarUrl} alt="" className="size-9 shrink-0 rounded-m3-full object-cover" />
              ) : (
                <span className="grid size-9 shrink-0 place-items-center rounded-m3-full bg-primary-container text-label-lg text-on-primary-container">
                  {userInitials ?? userName.slice(0, 2).toUpperCase()}
                </span>
              )}
              <span className="min-w-0 flex-1">
                <span className="block truncate text-title-sm text-on-surface">{userName}</span>
                {userRole && (
                  <span
                    className={cx(
                      "block truncate text-body-sm",
                      userSubtitleTone === "critical"
                        ? "text-error"
                        : userSubtitleTone === "primary"
                          ? "text-primary"
                          : "text-on-surface-variant",
                    )}
                  >
                    {userRole}
                  </span>
                )}
              </span>
            </button>
          )}
        </div>
      )}
    </nav>
  );
}

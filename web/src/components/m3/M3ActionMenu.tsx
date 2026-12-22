"use client";

import React, { useEffect, useRef, useState } from "react";
import { M3Icon, type M3IconName } from "./M3Icon";
import { cx, focusRing } from "./utils";

export interface M3ActionMenuItem {
  id: string;
  label: string;
  icon?: M3IconName;
  danger?: boolean;
  disabled?: boolean;
  onClick: () => void;
}

export interface M3ActionMenuProps {
  items: M3ActionMenuItem[];
  ariaLabel?: string;
  className?: string;
}

/**
 * Material 3 Overflow Menu triggered by a vertical 3-dots icon (more_vert).
 * Keeps secondary & risky actions (Edit, Archive, Revoke, Void, Deactivate,
 * Delete) tucked safely away from accidental taps on touchscreens.
 */
export function M3ActionMenu({
  items,
  ariaLabel = "More actions",
  className,
}: M3ActionMenuProps) {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    const onDown = (e: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    window.addEventListener("keydown", onKey);
    const id = window.setTimeout(() => window.addEventListener("mousedown", onDown), 0);
    return () => {
      window.clearTimeout(id);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("mousedown", onDown);
    };
  }, [open]);

  if (items.length === 0) return null;

  const regular = items.filter((i) => !i.danger);
  const dangerous = items.filter((i) => i.danger);

  return (
    <div ref={rootRef} className={cx("relative inline-flex shrink-0", className)}>
      <button
        type="button"
        aria-label={ariaLabel}
        title={ariaLabel}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={(e) => {
          e.stopPropagation();
          setOpen((v) => !v);
        }}
        className={cx(
          "grid size-10 place-items-center rounded-m3-full text-on-surface-variant transition-colors hover:bg-surface-container-high hover:text-on-surface",
          open && "bg-surface-container-high text-on-surface",
          focusRing,
        )}
      >
        <M3Icon name="more_vert" size={20} />
      </button>

      {open && (
        <div
          role="menu"
          aria-label={ariaLabel}
          className="m3-animate-fade absolute end-0 top-11 z-40 min-w-[196px] overflow-hidden rounded-m3-md border border-outline-variant bg-surface-container-high py-1.5 shadow-m3-3"
        >
          {regular.map((item) => (
            <button
              key={item.id}
              type="button"
              role="menuitem"
              disabled={item.disabled}
              onClick={(e) => {
                e.stopPropagation();
                setOpen(false);
                item.onClick();
              }}
              className="flex min-h-11 w-full items-center gap-3 px-4 py-2 text-start text-body-md text-on-surface transition-colors hover:bg-surface-container-highest disabled:opacity-40"
            >
              {item.icon && <M3Icon name={item.icon} size={18} className="text-on-surface-variant" />}
              <span className="flex-1 truncate">{item.label}</span>
            </button>
          ))}

          {regular.length > 0 && dangerous.length > 0 && (
            <div role="separator" className="my-1 border-t border-outline-variant/80" />
          )}

          {dangerous.map((item) => (
            <button
              key={item.id}
              type="button"
              role="menuitem"
              disabled={item.disabled}
              onClick={(e) => {
                e.stopPropagation();
                setOpen(false);
                item.onClick();
              }}
              className="flex min-h-11 w-full items-center gap-3 px-4 py-2 text-start text-body-md text-error transition-colors hover:bg-error-container/45 disabled:opacity-40"
            >
              {item.icon && <M3Icon name={item.icon} size={18} className="text-error" />}
              <span className="flex-1 truncate font-medium">{item.label}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

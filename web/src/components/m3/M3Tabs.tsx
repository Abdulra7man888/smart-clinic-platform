"use client";

import { useRef, useState, type KeyboardEvent } from "react";
import { M3Icon, type M3IconName } from "./M3Icon";
import { cx, focusRing } from "./utils";

/**
 * Tabs — Figma 30:215. Primary: icon+label (64px) or label-only (48px),
 * 3px rounded indicator inset to label width. Secondary: label-only,
 * full-width 2px indicator. Arrow-key navigation follows ARIA tabs pattern
 * (direction-aware for RTL).
 */
export interface M3Tab<T extends string = string> {
  value: T;
  label: string;
  icon?: M3IconName;
  badge?: number | string;
  disabled?: boolean;
}

export interface M3TabsProps<T extends string = string> {
  tabs: M3Tab<T>[];
  value?: T;
  defaultValue?: T;
  onChange?: (value: T) => void;
  variant?: "primary" | "secondary";
  ariaLabel: string;
  className?: string;
}

export function M3Tabs<T extends string = string>({
  tabs,
  value,
  defaultValue,
  onChange,
  variant = "primary",
  ariaLabel,
  className,
}: M3TabsProps<T>) {
  const [internal, setInternal] = useState<T | undefined>(
    defaultValue ?? tabs[0]?.value,
  );
  const current = value ?? internal;
  const listRef = useRef<HTMLDivElement>(null);

  const select = (v: T) => {
    if (value === undefined) setInternal(v);
    onChange?.(v);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (!["ArrowRight", "ArrowLeft", "Home", "End"].includes(e.key)) return;
    const rtl = document.documentElement.dir === "rtl";
    const forward = rtl ? "ArrowLeft" : "ArrowRight";
    const enabled = tabs.filter((t) => !t.disabled);
    const idx = enabled.findIndex((t) => t.value === current);
    let next = idx;
    if (e.key === "Home") next = 0;
    else if (e.key === "End") next = enabled.length - 1;
    else if (e.key === forward) next = (idx + 1) % enabled.length;
    else next = (idx - 1 + enabled.length) % enabled.length;
    const tab = enabled[next];
    if (!tab) return;
    e.preventDefault();
    select(tab.value);
    listRef.current
      ?.querySelector<HTMLButtonElement>(`[data-tab="${tab.value}"]`)
      ?.focus();
  };

  return (
    <div
      ref={listRef}
      role="tablist"
      aria-label={ariaLabel}
      onKeyDown={onKeyDown}
      className={cx(
        "flex max-w-full overflow-x-auto border-b border-surface-container-highest bg-surface",
        className,
      )}
    >
      {tabs.map((tab) => {
        const selected = tab.value === current;
        const withIcon = variant === "primary" && !!tab.icon;
        return (
          <button
            key={tab.value}
            type="button"
            role="tab"
            data-tab={tab.value}
            aria-selected={selected}
            tabIndex={selected ? 0 : -1}
            disabled={tab.disabled}
            onClick={() => select(tab.value)}
            className={cx(
              "relative flex shrink-0 flex-1 flex-col items-center justify-center gap-0.5 px-4",
              withIcon ? "h-16 pt-2" : "h-12",
              selected ? "text-primary" : "text-on-surface-variant hover:text-on-surface",
              "hover:bg-on-surface/8 disabled:pointer-events-none disabled:opacity-40",
              focusRing,
            )}
          >
            {withIcon && (
              <span className="relative">
                <M3Icon name={tab.icon!} size={24} filled={selected} />
                {tab.badge !== undefined && (
                  <span className="absolute -end-3 -top-1 grid min-h-4 min-w-4 place-items-center rounded-m3-full bg-error px-1 text-label-sm text-on-error">
                    {tab.badge}
                  </span>
                )}
              </span>
            )}
            <span
              className={cx(
                "relative whitespace-nowrap",
                variant === "primary" ? "text-title-sm" : "text-title-sm",
                !selected && variant === "secondary" && "text-on-surface-variant",
              )}
            >
              {tab.label}
              {selected && variant === "primary" && (
                <span
                  aria-hidden
                  className="absolute -bottom-[13px] start-0 end-0 h-[3px] rounded-t-m3-full bg-primary"
                  style={withIcon ? { bottom: -9 } : undefined}
                />
              )}
            </span>
            {selected && variant === "secondary" && (
              <span aria-hidden className="absolute inset-x-0 bottom-0 h-0.5 bg-primary" />
            )}
          </button>
        );
      })}
    </div>
  );
}

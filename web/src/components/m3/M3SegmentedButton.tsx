"use client";

import { useState } from "react";
import { M3Icon, type M3IconName } from "./M3Icon";
import { cx, focusRing } from "./utils";

/**
 * Segmented button — Figma 30:78: 40px pill outline container, segments
 * separated by outline dividers; selected segment = secondary-container
 * with a check icon. Supports single-select (default) and multi-select,
 * controlled or uncontrolled.
 */
export interface M3Segment<T extends string = string> {
  value: T;
  label: string;
  icon?: M3IconName;
  disabled?: boolean;
}

export interface M3SegmentedButtonProps<T extends string = string> {
  segments: M3Segment<T>[];
  /** Controlled value: single value, or array when `multiple`. */
  value?: T | T[];
  defaultValue?: T | T[];
  multiple?: boolean;
  onChange?: (value: T | T[]) => void;
  ariaLabel: string;
  className?: string;
  fullWidth?: boolean;
}

export function M3SegmentedButton<T extends string = string>({
  segments,
  value,
  defaultValue,
  multiple = false,
  onChange,
  ariaLabel,
  className,
  fullWidth = false,
}: M3SegmentedButtonProps<T>) {
  const [internal, setInternal] = useState<T | T[] | undefined>(defaultValue);
  const current = value ?? internal;
  const selectedSet = new Set<T>(
    current === undefined ? [] : Array.isArray(current) ? current : [current],
  );

  const toggle = (v: T) => {
    let next: T | T[];
    if (multiple) {
      const set = new Set(selectedSet);
      if (set.has(v)) set.delete(v);
      else set.add(v);
      next = [...set];
    } else {
      next = v;
    }
    if (value === undefined) setInternal(next);
    onChange?.(next);
  };

  return (
    <div
      role={multiple ? "group" : "radiogroup"}
      aria-label={ariaLabel}
      className={cx(
        "inline-flex h-10 max-w-full overflow-x-auto overflow-y-hidden rounded-m3-full border border-outline",
        fullWidth && "flex w-full",
        className,
      )}
    >
      {segments.map((seg, i) => {
        const selected = selectedSet.has(seg.value);
        return (
          <button
            key={seg.value}
            type="button"
            role={multiple ? undefined : "radio"}
            aria-checked={multiple ? undefined : selected}
            aria-pressed={multiple ? selected : undefined}
            disabled={seg.disabled}
            onClick={() => toggle(seg.value)}
            className={cx(
              "inline-flex min-w-12 shrink-0 flex-1 items-center justify-center gap-1.5 px-3 text-label-lg transition-colors",
              i > 0 && "border-s border-outline",
              selected
                ? "bg-secondary-container text-on-secondary-container"
                : "text-on-surface hover:bg-on-surface/8",
              "disabled:pointer-events-none disabled:text-on-surface/40",
              focusRing,
            )}
          >
            {selected ? (
              <M3Icon name="check" size={18} />
            ) : seg.icon ? (
              <M3Icon name={seg.icon} size={18} />
            ) : null}
            <span className="whitespace-nowrap">{seg.label}</span>
          </button>
        );
      })}
    </div>
  );
}

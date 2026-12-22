"use client";

import { useState, type ReactNode } from "react";
import { M3Icon } from "./M3Icon";
import { cx, focusRing } from "./utils";

/**
 * Selection controls — Figma 30:122 (Switch 52×32), 30:129 (Checkbox),
 * 30:135 (Radio). All have 48px touch targets, controlled + uncontrolled.
 */
interface ControlProps {
  checked?: boolean;
  defaultChecked?: boolean;
  onChange?: (checked: boolean) => void;
  disabled?: boolean;
  label?: ReactNode;
  description?: ReactNode;
  className?: string;
  ariaLabel?: string;
}

function useChecked(p: ControlProps) {
  const [internal, setInternal] = useState(!!p.defaultChecked);
  const checked = p.checked ?? internal;
  const toggle = () => {
    if (p.disabled) return;
    const next = !checked;
    if (p.checked === undefined) setInternal(next);
    p.onChange?.(next);
  };
  return { checked, toggle };
}

function Row({
  label, description, disabled, onClick, className, children, ariaLabel, role, checked,
}: {
  label?: ReactNode; description?: ReactNode; disabled?: boolean;
  onClick: () => void; className?: string; children: ReactNode;
  ariaLabel?: string; role: string; checked: boolean | "mixed";
}) {
  return (
    <button
      type="button"
      role={role}
      aria-checked={checked}
      aria-label={ariaLabel}
      disabled={disabled}
      onClick={onClick}
      className={cx(
        "group inline-flex min-h-12 items-center gap-3 rounded-m3-sm text-start",
        disabled && "pointer-events-none opacity-40",
        focusRing,
        className,
      )}
    >
      {children}
      {(label || description) && (
        <span className="flex flex-col">
          {label && <span className="text-body-lg text-on-surface">{label}</span>}
          {description && (
            <span className="text-body-md text-on-surface-variant">{description}</span>
          )}
        </span>
      )}
    </button>
  );
}

export function M3Switch(props: ControlProps) {
  const { checked, toggle } = useChecked(props);
  return (
    <Row {...props} role="switch" checked={checked} onClick={toggle}>
      <span
        aria-hidden
        className={cx(
          "relative h-8 w-[52px] shrink-0 rounded-m3-full border-2 transition-colors",
          checked
            ? "border-transparent bg-primary"
            : "border-outline bg-surface-container-highest",
        )}
      >
        <span
          className={cx(
            "absolute top-1/2 grid -translate-y-1/2 place-items-center rounded-m3-full transition-all",
            checked
              ? "start-[22px] size-6 bg-on-primary text-on-primary-container"
              : "start-1 size-4 bg-outline text-surface-container-highest group-hover:bg-on-surface-variant",
          )}
        >
          <M3Icon name={checked ? "check" : "close"} size={16} />
        </span>
      </span>
    </Row>
  );
}

export interface M3CheckboxProps extends ControlProps {
  indeterminate?: boolean;
  error?: boolean;
}

export function M3Checkbox(props: M3CheckboxProps) {
  const { checked, toggle } = useChecked(props);
  const active = checked || props.indeterminate;
  return (
    <Row
      {...props}
      role="checkbox"
      checked={props.indeterminate ? "mixed" : checked}
      onClick={toggle}
    >
      <span aria-hidden className="grid size-12 shrink-0 place-items-center">
        <span
          className={cx(
            "grid size-5 place-items-center rounded-[2px] border-2 transition-colors",
            active
              ? props.error
                ? "border-transparent bg-error text-on-error"
                : "border-transparent bg-primary text-on-primary"
              : props.error
                ? "border-error bg-transparent"
                : "border-on-surface-variant bg-transparent group-hover:border-on-surface",
          )}
        >
          {props.indeterminate ? (
            <span className="h-0.5 w-3 rounded bg-current" />
          ) : checked ? (
            <M3Icon name="check" size={16} weight={600} />
          ) : null}
        </span>
      </span>
    </Row>
  );
}

export interface M3RadioProps extends Omit<ControlProps, "onChange"> {
  value: string;
  name?: string;
  onChange?: (value: string) => void;
}

export function M3Radio(props: M3RadioProps) {
  const [internal, setInternal] = useState(!!props.defaultChecked);
  const checked = props.checked ?? internal;
  const select = () => {
    if (props.disabled) return;
    if (props.checked === undefined) setInternal(true);
    props.onChange?.(props.value);
  };
  return (
    <Row {...props} role="radio" checked={checked} onClick={select}>
      <span aria-hidden className="grid size-12 shrink-0 place-items-center">
        <span
          className={cx(
            "grid size-5 place-items-center rounded-m3-full border-2 transition-colors",
            checked
              ? "border-primary"
              : "border-on-surface-variant group-hover:border-on-surface",
          )}
        >
          {checked && <span className="size-2.5 rounded-m3-full bg-primary" />}
        </span>
      </span>
    </Row>
  );
}

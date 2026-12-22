"use client";

import {
  useId,
  type InputHTMLAttributes,
  type ReactNode,
  type SelectHTMLAttributes,
} from "react";
import { M3Icon, type M3IconName } from "./M3Icon";
import { cx } from "./utils";

/**
 * Text fields & search — Figma 30:167 (Text Field, 56px) and
 * 30:168 (Search Bar, 56px pill, surface-container-high).
 * Floating label; helper/error text below with 4px gap, 16px inset.
 */
export interface M3TextFieldProps
  extends Omit<InputHTMLAttributes<HTMLInputElement>, "size"> {
  label: string;
  variant?: "outlined" | "filled";
  helperText?: string;
  errorText?: string;
  leadingIcon?: M3IconName;
  trailing?: ReactNode;
  containerClassName?: string;
}

export function M3TextField({
  label,
  variant = "outlined",
  helperText,
  errorText,
  leadingIcon,
  trailing,
  containerClassName,
  className,
  id,
  disabled,
  placeholder,
  ...rest
}: M3TextFieldProps) {
  const autoId = useId();
  const inputId = id ?? autoId;
  const error = !!errorText;
  const describedBy = errorText || helperText ? `${inputId}-support` : undefined;

  return (
    <div className={cx("flex w-full min-w-0 max-w-full flex-col gap-1.5", containerClassName)}>
      <label
        htmlFor={inputId}
        className={cx(
          "text-label-sm uppercase tracking-[0.5px]",
          error ? "text-error" : "text-on-surface-variant",
        )}
      >
        {label}
      </label>
      <div
        className={cx(
          "group relative flex h-12 items-center gap-2.5 px-3.5 transition-colors",
          variant === "outlined"
            ? cx(
                "rounded-m3-md border bg-surface-container-lowest",
                error
                  ? "border-error focus-within:border-2"
                  : "border-outline-variant focus-within:border-2 focus-within:border-primary hover:border-outline",
              )
            : cx(
                "rounded-m3-md border border-transparent bg-surface-container-low",
                error
                  ? "border-error focus-within:border-2"
                  : "focus-within:border-2 focus-within:border-primary",
              ),
          disabled && "pointer-events-none opacity-40",
        )}
      >
        {leadingIcon && (
          <M3Icon name={leadingIcon} size={20} className="shrink-0 text-on-surface-variant" />
        )}
        <input
          id={inputId}
          disabled={disabled}
          placeholder={placeholder}
          aria-invalid={error || undefined}
          aria-describedby={describedBy}
          className={cx(
            "h-full min-w-0 flex-1 bg-transparent text-body-md text-on-surface caret-primary outline-none placeholder:text-on-surface-variant/70",
            className,
          )}
          {...rest}
        />
        {trailing && <span className="-me-2 flex shrink-0 items-center">{trailing}</span>}
      </div>
      {(errorText || helperText) && (
        <p
          id={describedBy}
          role={error ? "alert" : undefined}
          className={cx(
            "px-1 text-body-sm",
            error ? "text-error" : "text-on-surface-variant",
          )}
        >
          {errorText ?? helperText}
        </p>
      )}
    </div>
  );
}

export interface M3SelectProps extends SelectHTMLAttributes<HTMLSelectElement> {
  label: string;
  helperText?: string;
  errorText?: string;
  containerClassName?: string;
}

/** Outlined select matching the text-field geometry (56px, radius 4). */
export function M3Select({
  label,
  helperText,
  errorText,
  containerClassName,
  className,
  id,
  disabled,
  children,
  ...rest
}: M3SelectProps) {
  const autoId = useId();
  const selectId = id ?? autoId;
  const error = !!errorText;
  return (
    <div className={cx("flex w-full min-w-0 max-w-full flex-col gap-1.5", containerClassName)}>
      <label
        htmlFor={selectId}
        className={cx(
          "text-label-sm uppercase tracking-[0.5px]",
          error ? "text-error" : "text-on-surface-variant",
        )}
      >
        {label}
      </label>
      <div
        className={cx(
          "relative flex h-12 items-center rounded-m3-md border bg-surface-container-lowest transition-colors",
          error
            ? "border-error focus-within:border-2"
            : "border-outline-variant focus-within:border-2 focus-within:border-primary hover:border-outline",
          disabled && "pointer-events-none opacity-40",
        )}
      >
        <select
          id={selectId}
          disabled={disabled}
          aria-invalid={error || undefined}
          className={cx(
            "h-full w-full min-w-0 flex-1 appearance-none truncate bg-transparent ps-3.5 pe-10 text-body-md text-on-surface outline-none",
            className,
          )}
          {...rest}
        >
          {children}
        </select>
        <M3Icon
          name="chevron_right"
          size={20}
          className="pointer-events-none absolute end-3 rotate-90 text-on-surface-variant rtl:-rotate-90"
        />
      </div>
      {(errorText || helperText) && (
        <p className={cx("px-1 text-body-sm", error ? "text-error" : "text-on-surface-variant")}>
          {errorText ?? helperText}
        </p>
      )}
    </div>
  );
}

export interface M3SearchBarProps
  extends Omit<InputHTMLAttributes<HTMLInputElement>, "size" | "type"> {
  trailing?: ReactNode;
  containerClassName?: string;
}

/** Search bar — Figma 30:168: 56px pill, surface-container-high, elev. 1. */
export function M3SearchBar({
  trailing,
  containerClassName,
  className,
  placeholder = "Search",
  ...rest
}: M3SearchBarProps) {
  return (
    <div
      role="search"
      className={cx(
        "flex h-14 w-full min-w-0 max-w-full items-center gap-1 rounded-m3-full bg-surface-container-high ps-4 pe-2 shadow-m3-1",
        "focus-within:shadow-m3-2",
        containerClassName,
      )}
    >
      <M3Icon name="search" size={24} className="text-on-surface" />
      <input
        type="search"
        placeholder={placeholder}
        aria-label={placeholder}
        className={cx(
          "h-full min-w-0 flex-1 bg-transparent px-2 text-body-lg text-on-surface caret-primary outline-none placeholder:text-on-surface-variant",
          className,
        )}
        {...rest}
      />
      {trailing}
    </div>
  );
}

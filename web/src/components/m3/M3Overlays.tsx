"use client";

import { useEffect, type ReactNode } from "react";
import { M3Button } from "./M3Button";
import { M3Icon, type M3IconName } from "./M3Icon";
import { cx, focusRing } from "./utils";

/**
 * Overlays — Figma 30:250 Dialog (radius 28, surface-container-high,
 * 380px), 30:262 Bottom Sheet (top radius 28, 32×4 drag handle),
 * 30:269 Side Sheet (400px, logical-end), 30:275 Snackbar (inverse).
 * Scrim = scrim token at 32%. Escape closes; body scroll locks.
 */
function useOverlay(open: boolean, onClose?: () => void) {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose?.();
    document.addEventListener("keydown", onKey);
    const prev = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    return () => {
      document.removeEventListener("keydown", onKey);
      document.body.style.overflow = prev;
    };
  }, [open, onClose]);
}

function Scrim({ onClose, children, align }: {
  onClose?: () => void; children: ReactNode; align: string;
}) {
  return (
    <div
      className={cx("m3-animate-fade fixed inset-0 z-50 flex bg-scrim/32", align)}
      onMouseDown={(e) => e.target === e.currentTarget && onClose?.()}
    >
      {children}
    </div>
  );
}

export interface M3DialogProps {
  open: boolean;
  onClose?: () => void;
  icon?: M3IconName;
  title: ReactNode;
  children?: ReactNode;
  confirmLabel?: string;
  cancelLabel?: string;
  onConfirm?: () => void;
  destructive?: boolean;
}

export function M3Dialog({
  open, onClose, icon, title, children,
  confirmLabel = "Confirm", cancelLabel = "Cancel", onConfirm, destructive,
}: M3DialogProps) {
  useOverlay(open, onClose);
  if (!open) return null;
  return (
    <Scrim onClose={onClose} align="items-center justify-center p-4">
      <div
        role="alertdialog"
        aria-modal="true"
        aria-label={typeof title === "string" ? title : undefined}
        className="m3-animate-slide-up flex w-full max-w-[380px] flex-col gap-4 rounded-m3-xl bg-surface-container-high p-6 shadow-m3-3"
      >
        {icon && (
          <M3Icon
            name={icon}
            size={24}
            className={cx("self-center", destructive ? "text-error" : "text-secondary")}
          />
        )}
        <h2 className={cx("text-headline-sm text-on-surface", icon && "text-center")}>
          {title}
        </h2>
        {children && <div className="text-body-md text-on-surface-variant">{children}</div>}
        <div className="flex items-center justify-end gap-2 pt-2">
          <M3Button variant="text" onClick={onClose}>{cancelLabel}</M3Button>
          <M3Button
            variant={destructive ? "destructive" : "filled"}
            onClick={onConfirm ?? onClose}
          >
            {confirmLabel}
          </M3Button>
        </div>
      </div>
    </Scrim>
  );
}

export interface M3BottomSheetProps {
  open: boolean;
  onClose?: () => void;
  title?: ReactNode;
  children: ReactNode;
  className?: string;
}

export function M3BottomSheet({ open, onClose, title, children, className }: M3BottomSheetProps) {
  useOverlay(open, onClose);
  if (!open) return null;
  return (
    <Scrim onClose={onClose} align="items-end justify-center">
      <div
        role="dialog"
        aria-modal="true"
        aria-label={typeof title === "string" ? title : undefined}
        className={cx(
          "m3-animate-slide-up max-h-[90dvh] w-full max-w-[640px] overflow-y-auto rounded-t-m3-xl bg-surface-container-low px-6 pb-8 shadow-m3-1",
          className,
        )}
      >
        <div aria-hidden className="mx-auto mb-4 mt-2 h-1 w-8 rounded-m3-full bg-on-surface-variant/40" />
        {title && <h2 className="pb-4 text-title-lg text-on-surface">{title}</h2>}
        {children}
      </div>
    </Scrim>
  );
}

export interface M3SideSheetProps {
  open: boolean;
  onClose?: () => void;
  title: ReactNode;
  children: ReactNode;
  footer?: ReactNode;
  closeLabel?: string;
  /** Logical edge to anchor sheet: "end" (Notifications) or "start" (Mobile Drawer). */
  side?: "start" | "end";
}

/** Side sheet anchored to logical start or end (mirrors in RTL). */
export function M3SideSheet({
  open, onClose, title, children, footer, closeLabel = "Close", side = "end",
}: M3SideSheetProps) {
  useOverlay(open, onClose);
  if (!open) return null;
  return (
    <Scrim onClose={onClose} align={side === "start" ? "justify-start" : "justify-end"}>
      <aside
        role="dialog"
        aria-modal="true"
        aria-label={typeof title === "string" ? title : undefined}
        className={cx(
          "m3-animate-fade flex h-full w-full max-w-[min(360px,86%)] flex-col bg-surface-container-low shadow-m3-1",
          side === "start" ? "rounded-e-m3-lg" : "rounded-s-m3-lg",
        )}
      >
        <header className="flex items-center gap-2 p-4 ps-6">
          <h2 className="flex-1 text-title-lg text-on-surface">{title}</h2>
          <button
            type="button"
            aria-label={closeLabel}
            onClick={onClose}
            className={cx("grid size-12 place-items-center rounded-m3-full text-on-surface-variant hover:bg-on-surface-variant/8", focusRing)}
          >
            <M3Icon name="close" size={24} />
          </button>
        </header>
        <div className="flex-1 overflow-y-auto px-6 pb-6">{children}</div>
        {footer && <footer className="border-t border-outline-variant p-4">{footer}</footer>}
      </aside>
    </Scrim>
  );
}

export interface M3SnackbarProps {
  open: boolean;
  message: ReactNode;
  actionLabel?: string;
  onAction?: () => void;
  onClose?: () => void;
  closeLabel?: string;
  className?: string;
}

/** Snackbar — Figma 30:275: min 48px, radius 4, inverse-surface. */
export function M3Snackbar({
  open, message, actionLabel, onAction, onClose,
  closeLabel = "Dismiss", className,
}: M3SnackbarProps) {
  if (!open) return null;
  return (
    <div
      role="status"
      className={cx(
        "m3-animate-slide-up fixed bottom-4 start-4 end-4 z-50 mx-auto flex min-h-12 max-w-[568px] items-center gap-2 rounded-m3-xs bg-inverse-surface py-2 pe-2 ps-4 shadow-m3-3 @min-[640px]:start-auto",
        className,
      )}
    >
      <p className="flex-1 text-body-md text-inverse-on-surface">{message}</p>
      {actionLabel && (
        <button
          type="button"
          onClick={onAction}
          className={cx("h-10 rounded-m3-full px-3 text-label-lg text-inverse-primary hover:bg-inverse-on-surface/8", focusRing)}
        >
          {actionLabel}
        </button>
      )}
      {onClose && (
        <button
          type="button"
          aria-label={closeLabel}
          onClick={onClose}
          className={cx("grid size-10 place-items-center rounded-m3-full text-inverse-on-surface hover:bg-inverse-on-surface/8", focusRing)}
        >
          <M3Icon name="close" size={20} />
        </button>
      )}
    </div>
  );
}

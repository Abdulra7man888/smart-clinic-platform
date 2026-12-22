"use client";

import React, { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import { M3Snackbar } from "@/components/m3/M3Overlays";

export interface ToastOptions {
  message: string;
  actionLabel?: string;
  onAction?: () => void;
  durationMs?: number;
}

interface ToastContextValue {
  showToast: (opts: ToastOptions | string) => void;
  dismissToast: () => void;
}

const DEFAULT_VALUE: ToastContextValue = {
  showToast: () => undefined,
  dismissToast: () => undefined,
};

const ToastContext = createContext<ToastContextValue>(DEFAULT_VALUE);

/**
 * Global Material 3 Snackbar / Undo toast provider.
 * Gives every mutation across Desktop, Tablet, and Mobile immediate confirmation
 * and optional one-tap Undo recovery.
 */
export function ToastProvider({ children }: { children: React.ReactNode }) {
  const [current, setCurrent] = useState<ToastOptions | null>(null);
  const timerRef = useRef<number | null>(null);

  const clearTimer = () => {
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
      timerRef.current = null;
    }
  };

  const dismissToast = useCallback(() => {
    clearTimer();
    setCurrent(null);
  }, []);

  const showToast = useCallback((opts: ToastOptions | string) => {
    clearTimer();
    const normalized: ToastOptions = typeof opts === "string" ? { message: opts } : opts;
    setCurrent(normalized);
    const ttl = normalized.durationMs ?? (normalized.onAction ? 7000 : 4500);
    if (ttl > 0 && typeof window !== "undefined") {
      timerRef.current = window.setTimeout(() => {
        setCurrent(null);
        timerRef.current = null;
      }, ttl);
    }
  }, []);

  useEffect(() => clearTimer, []);

  return (
    <ToastContext.Provider value={{ showToast, dismissToast }}>
      {children}
      <M3Snackbar
        open={current !== null}
        message={current?.message ?? ""}
        actionLabel={current?.actionLabel}
        onAction={() => {
          const fn = current?.onAction;
          dismissToast();
          fn?.();
        }}
        onClose={dismissToast}
      />
    </ToastContext.Provider>
  );
}

export function useToast(): ToastContextValue {
  return useContext(ToastContext);
}

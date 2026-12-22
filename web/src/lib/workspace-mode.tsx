"use client";

import React, { createContext, useCallback, useContext, useEffect, useState } from "react";

import type { M3StateVariant } from "@/components/m3/M3StateView";

export type DoctorWorkspaceMode = "full" | "lite";
export type ViewportPreviewMode = "responsive" | "desktop" | "tablet" | "mobile";
export type GlobalStatePreview = "" | M3StateVariant;

const VALID_STATE_PREVIEWS: ReadonlySet<string> = new Set([
  "loading", "empty", "error", "conflict", "offline",
  "audioOnly", "incorrectCode", "paymentDeclined", "cameraAccess", "autoRefunded",
]);

/**
 * Figma Doctor Companion ("Lite Mode") — strictly the 6 canonical companion
 * screens (SCR-028, 030, 031, 033, 034, 037B) with 4 primary destinations.
 */
export const DOCTOR_LITE_NAV_IDS: ReadonlySet<string> = new Set([
  "queue",
  "waiting",
  "labs",
  "patients",
]);

export const DOCTOR_LITE_ALLOWED_PREFIXES = [
  "/doctor",
  "/doctor/waiting-room",
  "/doctor/video",
  "/doctor/prescriptions",
  "/doctor/labs",
  "/doctor/patients",
] as const;

export function isDoctorLitePath(pathname: string): boolean {
  if (pathname === "/doctor") return true;
  return DOCTOR_LITE_ALLOWED_PREFIXES.slice(1).some((p) => pathname.startsWith(p));
}

interface WorkspaceModeContextValue {
  doctorMode: DoctorWorkspaceMode;
  setDoctorMode: (mode: DoctorWorkspaceMode) => void;
  toggleDoctorMode: () => void;
  viewportPreview: ViewportPreviewMode;
  setViewportPreview: (mode: ViewportPreviewMode) => void;
  statePreview: GlobalStatePreview;
  setStatePreview: (state: GlobalStatePreview) => void;
}

const DEFAULT_VALUE: WorkspaceModeContextValue = {
  doctorMode: "full",
  setDoctorMode: () => undefined,
  toggleDoctorMode: () => undefined,
  viewportPreview: "responsive",
  setViewportPreview: () => undefined,
  statePreview: "",
  setStatePreview: () => undefined,
};

const WorkspaceModeContext = createContext<WorkspaceModeContextValue>(DEFAULT_VALUE);

const DOCTOR_MODE_KEY = "sc.doctorMode";
const VIEWPORT_KEY = "sc.viewportPreview";

export function WorkspaceModeProvider({ children }: { children: React.ReactNode }) {
  const [doctorMode, setDoctorModeState] = useState<DoctorWorkspaceMode>("full");
  const [viewportPreview, setViewportPreviewState] = useState<ViewportPreviewMode>("responsive");
  const [statePreview, setStatePreview] = useState<GlobalStatePreview>("");

  useEffect(() => {
    try {
      const params = new URLSearchParams(window.location.search);
      const urlMode = params.get("mode");
      const urlViewport = params.get("viewport");
      const urlState = params.get("state");

      if (urlMode === "lite" || urlMode === "full") {
        setDoctorModeState(urlMode);
        window.sessionStorage.setItem(DOCTOR_MODE_KEY, urlMode);
      } else {
        const saved = window.sessionStorage.getItem(DOCTOR_MODE_KEY);
        if (saved === "lite" || saved === "full") setDoctorModeState(saved);
      }

      if (
        process.env.NODE_ENV === "development" &&
        (urlViewport === "responsive" || urlViewport === "desktop" || urlViewport === "tablet" || urlViewport === "mobile")
      ) {
        setViewportPreviewState(urlViewport);
        window.sessionStorage.setItem(VIEWPORT_KEY, urlViewport);
      } else if (process.env.NODE_ENV === "development") {
        const savedVp = window.sessionStorage.getItem(VIEWPORT_KEY);
        if (savedVp === "desktop" || savedVp === "tablet" || savedVp === "mobile") {
          setViewportPreviewState(savedVp);
        }
      }

      if (process.env.NODE_ENV === "development" && urlState && VALID_STATE_PREVIEWS.has(urlState)) {
        setStatePreview(urlState as M3StateVariant);
      }
    } catch {
      // Ignore storage errors in restricted contexts
    }
  }, []);

  const setDoctorMode = useCallback((mode: DoctorWorkspaceMode) => {
    setDoctorModeState(mode);
    try {
      window.sessionStorage.setItem(DOCTOR_MODE_KEY, mode);
    } catch {
      // Ignore
    }
  }, []);

  const toggleDoctorMode = useCallback(() => {
    setDoctorModeState((prev) => {
      const next: DoctorWorkspaceMode = prev === "full" ? "lite" : "full";
      try {
        window.sessionStorage.setItem(DOCTOR_MODE_KEY, next);
      } catch {
        // Ignore
      }
      return next;
    });
  }, []);

  const setViewportPreview = useCallback((mode: ViewportPreviewMode) => {
    setViewportPreviewState(mode);
    try {
      window.sessionStorage.setItem(VIEWPORT_KEY, mode);
    } catch {
      // Ignore
    }
  }, []);

  return (
    <WorkspaceModeContext.Provider
      value={{
        doctorMode,
        setDoctorMode,
        toggleDoctorMode,
        viewportPreview,
        setViewportPreview,
        statePreview,
        setStatePreview,
      }}
    >
      {children}
    </WorkspaceModeContext.Provider>
  );
}

export function useWorkspaceMode(): WorkspaceModeContextValue {
  return useContext(WorkspaceModeContext);
}

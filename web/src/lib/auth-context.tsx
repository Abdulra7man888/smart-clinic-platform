"use client";

import React, { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { usePathname } from "next/navigation";
import {
  apiRequest,
  type ApiHeadersContext,
  type AuthTokenResponseDto,
  type BreakGlassEventDto,
  type UserProfileDto,
} from "./api-client";
import { useI18n } from "./i18n";

const PUBLIC_UNAUTH_PREFIXES = [
  "/login",
  "/signup",
  "/reset-password",
  "/verify-rx",
  "/guest-join",
];

let sharedRefreshPromise: Promise<AuthTokenResponseDto | null> | null = null;

async function fetchRefreshOnce(locale: string): Promise<AuthTokenResponseDto | null> {
  if (!sharedRefreshPromise) {
    sharedRefreshPromise = (async () => {
      try {
        const res = await fetch("/api/session/refresh", {
          method: "POST",
          headers: { "Accept-Language": locale },
        });
        if (!res.ok) return null;
        const data = (await res.json()) as AuthTokenResponseDto;
        return data.access_token ? data : null;
      } catch {
        return null;
      } finally {
        sharedRefreshPromise = null;
      }
    })();
  }
  return sharedRefreshPromise;
}

interface ActiveBreakGlassState {
  id: string;
  patientId: string;
  expiresAt: string;
}

interface AuthContextValue {
  accessToken: string | null;
  user: UserProfileDto | null;
  isHydrating: boolean;
  activeClinicId: string | null;
  activePatientProfileId: string | null;
  activeBreakGlass: ActiveBreakGlassState | null;
  setActiveClinicId: (id: string | null) => void;
  setActivePatientProfileId: (id: string | null) => void;
  setActiveBreakGlass: (bg: ActiveBreakGlassState | null) => void;
  applyAuthResponse: (resp: AuthTokenResponseDto) => void;
  refreshSession: () => Promise<boolean>;
  logout: () => Promise<void>;
  revokeBreakGlass: () => Promise<void>;
  headersCtx: (overrides?: Partial<ApiHeadersContext>) => ApiHeadersContext;
  workspaceHomeForRole: (role?: UserProfileDto["role"]) => string;
}

const AuthContext = createContext<AuthContextValue | null>(null);

export function workspaceHomeForRole(role?: UserProfileDto["role"]): string {
  switch (role) {
    case "Patient":
      return "/patient";
    case "Doctor":
      return "/doctor";
    case "Nurse":
      return "/nurse";
    case "Receptionist":
      return "/reception";
    case "BillingSpecialist":
      return "/billing";
    case "Admin":
      return "/admin";
    default:
      return "/login";
  }
}

export function AuthProvider({ children }: { children: React.ReactNode }) {
  const pathname = usePathname();
  const { locale, setLocale } = useI18n();
  const localeRef = useRef(locale);
  localeRef.current = locale;
  const [accessToken, setAccessToken] = useState<string | null>(null);
  const [user, setUser] = useState<UserProfileDto | null>(null);
  const [isHydrating, setIsHydrating] = useState(true);
  const [activeClinicId, setActiveClinicId] = useState<string | null>(null);
  const [activePatientProfileId, setActivePatientProfileId] = useState<string | null>(null);
  const [activeBreakGlass, setActiveBreakGlass] = useState<ActiveBreakGlassState | null>(null);

  const applyAuthResponse = useCallback(
    (resp: AuthTokenResponseDto) => {
      if (resp.access_token) {
        setAccessToken(resp.access_token);
      }
      if (resp.user) {
        setUser(resp.user);
        if (resp.user.preferred_locale === "ar" || resp.user.preferred_locale === "en") {
          setLocale(resp.user.preferred_locale);
        }
        if (resp.user.clinic_ids && resp.user.clinic_ids.length > 0) {
          setActiveClinicId((prev) => prev ?? resp.user?.clinic_ids?.[0] ?? null);
        }
        if (resp.user.patient_id) {
          setActivePatientProfileId((prev) => prev ?? resp.user?.patient_id ?? null);
        }
      }
    },
    [setLocale],
  );

  const refreshSession = useCallback(async (): Promise<boolean> => {
    const data = await fetchRefreshOnce(localeRef.current);
    if (!data?.access_token) return false;
    applyAuthResponse(data);
    return true;
  }, [applyAuthResponse]);

  useEffect(() => {
    let active = true;
    refreshSession().finally(() => {
      if (active) setIsHydrating(false);
    });
    return () => {
      active = false;
    };
  }, [refreshSession]);

  const isPublicPath =
    pathname === "/" ||
    PUBLIC_UNAUTH_PREFIXES.some((prefix) => pathname?.startsWith(prefix));

  const logout = useCallback(async () => {
    await fetch("/api/session/logout", {
      method: "POST",
      keepalive: true,
      headers: accessToken ? { Authorization: `Bearer ${accessToken}` } : {},
    }).catch(() => undefined);
    setAccessToken(null);
    setUser(null);
    setActiveClinicId(null);
    setActivePatientProfileId(null);
    setActiveBreakGlass(null);
  }, [accessToken]);

  const headersCtx = useCallback(
    (overrides?: Partial<ApiHeadersContext>): ApiHeadersContext => ({
      accessToken,
      locale,
      clinicId: activeClinicId,
      patientProfileId: activePatientProfileId,
      breakGlassId: activeBreakGlass?.id ?? null,
      ...overrides,
    }),
    [accessToken, locale, activeClinicId, activePatientProfileId, activeBreakGlass],
  );

  const revokeBreakGlass = useCallback(async () => {
    if (!activeBreakGlass) return;
    await apiRequest<BreakGlassEventDto>(`/compliance/break-glass/${activeBreakGlass.id}/revoke`, {
      method: "POST",
      ctx: headersCtx(),
      onTokenRefreshed: applyAuthResponse,
    });
    setActiveBreakGlass(null);
  }, [activeBreakGlass, applyAuthResponse, headersCtx]);

  const value = useMemo<AuthContextValue>(
    () => ({
      accessToken,
      user,
      isHydrating,
      activeClinicId,
      activePatientProfileId,
      activeBreakGlass,
      setActiveClinicId,
      setActivePatientProfileId,
      setActiveBreakGlass,
      applyAuthResponse,
      refreshSession,
      logout,
      revokeBreakGlass,
      headersCtx,
      workspaceHomeForRole,
    }),
    [
      accessToken,
      user,
      isHydrating,
      activeClinicId,
      activePatientProfileId,
      activeBreakGlass,
      applyAuthResponse,
      refreshSession,
      logout,
      revokeBreakGlass,
      headersCtx,
    ],
  );

  return (
    <AuthContext.Provider value={value}>
      {isHydrating && !isPublicPath ? (
        <div
          role="status"
          className="grid min-h-dvh place-items-center bg-surface text-body-md text-on-surface-variant"
        >
          {locale === "ar" ? "جارٍ استعادة الجلسة…" : "Restoring session…"}
        </div>
      ) : (
        children
      )}
    </AuthContext.Provider>
  );
}

export function useAuth(): AuthContextValue {
  const ctx = useContext(AuthContext);
  if (!ctx) throw new Error("useAuth must be used within AuthProvider");
  return ctx;
}

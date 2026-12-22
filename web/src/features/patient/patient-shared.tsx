"use client";
/** Batch 2 shared patient helpers — 1:1 Figma Page 04 Desktop & Mobile Shell. */
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useRouter } from "next/navigation";
import { M3AppShell, M3Icon, M3StateView } from "@/components/m3";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { L } from "@/features/auth/auth-api";
export { L };
export type Rec = Record<string, unknown>;
export const rec = (v: unknown): Rec => (v && typeof v === "object" ? (v as Rec) : {});
export function pickStr(v: unknown, keys: string[]): string | undefined {
  const r = rec(v);
  for (const k of keys) if (typeof r[k] === "string" && r[k]) return r[k] as string;
  return undefined;
}
export function pickNum(v: unknown, keys: string[]): number | undefined {
  const r = rec(v);
  for (const k of keys) if (typeof r[k] === "number") return r[k] as number;
  return undefined;
}
export function initials(name?: string): string {
  if (!name) return "؟";
  return name.replace(/^Dr\.?\s+/i, "").split(/\s+/).slice(0, 2)
    .map((w) => w[0]?.toUpperCase() ?? "").join("") || "؟";
}
export function money(amount: number | undefined, locale: string, currency = "SAR"): string {
  if (amount === undefined) return "—";
  return `${amount.toLocaleString(locale === "ar" ? "ar-SA" : "en-GB")} ${L(locale as "en" | "ar", currency, "ر.س")}`;
}
export function useLoad<T>(fn: () => Promise<T>, deps: unknown[], initial?: T) {
  const { isHydrating, accessToken } = useAuth();
  const [data, setData] = useState<T | undefined>(initial);
  const [error, setError] = useState<unknown>(null);
  const [loading, setLoading] = useState(initial === undefined);
  const reload = useCallback(async () => {
    setLoading(true); setError(null);
    try { setData(await fn()); } catch (e) { setError(e); }
    finally { setLoading(false); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [...deps, accessToken]);
  useEffect(() => {
    if (initial !== undefined || isHydrating) return;
    void reload();
  }, [reload, initial, isHydrating]);
  return { data, setData, error, loading: loading || (initial === undefined && isHydrating), reload };
}
export function PatientShell({
  activePath, title, topAction, notificationBadge, children,
}: {
  activePath: string;
  title: string;
  subtitle?: string;
  topAction?: ReactNode;
  notificationBadge?: number;
  children: ReactNode;
}) {
  const auth = useAuth();
  const { locale } = useI18n();
  const router = useRouter();
  const unauth = !auth.isHydrating && !auth.user;
  const rawAr = auth.user?.full_name_ar;
  const validAr = rawAr && !/\?{2,}|^\?+$|\uFFFD/.test(rawAr.trim()) ? rawAr.trim() : undefined;
  const firstName = (
    locale === "ar" && validAr
      ? validAr
      : auth.user?.full_name ?? ""
  ).split(/\s+/)[0];
  const isDependent = Boolean(
    auth.activePatientProfileId && auth.activePatientProfileId !== auth.user?.patient_id,
  );

  const profilePill = auth.user ? (
    <button
      type="button"
      onClick={() => router.push("/patient/dependents")}
      className="inline-flex h-8 max-w-[128px] items-center gap-1 rounded-m3-full bg-surface-container-high px-2.5 text-label-md text-on-surface transition-colors hover:bg-surface-container-highest @min-[640px]:max-w-none @min-[640px]:px-3"
    >
      <span className="truncate">
        {isDependent
          ? L(locale, "Dependent", "تابع")
          : `${firstName || L(locale, "Me", "أنا")} (${L(locale, "Me", "أنا")})`}
      </span>
      <M3Icon name="expand_more" size={16} className="shrink-0 text-on-surface-variant" />
    </button>
  ) : undefined;

  return (
    <M3AppShell
      activePath={activePath}
      title={title}
      titleAccessory={profilePill}
      topAction={topAction}
      notificationBadge={notificationBadge}
    >
      {unauth ? (
        <M3StateView
          variant="error"
          title={L(locale, "Sign in required", "يلزم تسجيل الدخول")}
          description={L(locale, "Please sign in to view your patient portal.",
            "يرجى تسجيل الدخول لعرض بوابة المريض.")}
          actionLabel={L(locale, "Sign In", "تسجيل الدخول")}
          onAction={() => router.push("/login")}
        />
      ) : children}
    </M3AppShell>
  );
}
export function LoadingOrError({ loading, error, onRetry }: {
  loading: boolean; error: unknown; onRetry: () => void;
}) {
  const { locale } = useI18n();
  const router = useRouter();
  if (loading) return <M3StateView variant="loading"
    title={L(locale, "Loading…", "جارٍ التحميل…")} />;
  if (error) {
    const friendly = humanizeApiError(error, locale);
    const handleAction = () => {
      if (friendly.recoveryAction === "login") router.push("/login");
      else if (friendly.recoveryAction === "consent") router.push("/consent-gate");
      else if (friendly.recoveryAction === "breakGlass") router.push("/forbidden");
      else onRetry();
    };
    return (
      <M3StateView
        variant={friendly.variant}
        title={friendly.title}
        description={`${friendly.detail} ${friendly.nextStep}`}
        actionLabel={friendly.actionLabel}
        onAction={handleAction}
      />
    );
  }
  return null;
}

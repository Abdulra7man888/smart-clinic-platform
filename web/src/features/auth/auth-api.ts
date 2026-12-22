/**
 * Batch 1 shared auth helpers — SCR-001..004, SCR-007 (Figma Page 03).
 * Session BFF routes (/api/session/*) are Next route handlers, so they are
 * called with fetch; backend paths go through apiRequest from
 * @/lib/api-client. Errors surface ApiClientError problem.detail.
 */
import {
  ApiClientError,
  type AuthTokenResponseDto,
} from "@/lib/api-client";

export type Locale = "en" | "ar";
/** Local bilingual label picker (i18n t() keys are app-owned). */
export function L(locale: Locale, en: string, ar: string): string {
  return locale === "ar" ? ar : en;
}

export function errorMessage(err: unknown, locale: Locale): string {
  if (err instanceof ApiClientError) {
    return err.problem.detail || err.problem.title || err.message;
  }
  if (err instanceof Error && err.message) return err.message;
  return L(locale, "Something went wrong. Please try again.",
    "حدث خطأ ما. يرجى المحاولة مرة أخرى.");
}

/** POST JSON to a Next BFF session route; throws ApiClientError on failure. */
export async function sessionPost<T>(path: string, body: unknown): Promise<T> {
  const res = await fetch(path, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
  const json = (await res.json().catch(() => null)) as
    | { data?: T; code?: string; detail?: string; title?: string;
        problem?: { code?: string; detail?: string; title?: string } }
    | T | null;
  if (!res.ok) {
    const p = (json ?? {}) as {
      code?: string; detail?: string; title?: string;
      problem?: { code?: string; detail?: string; title?: string };
    };
    const problem = p.problem ?? p;
    throw new ApiClientError({
      code: problem.code ?? "error",
      detail: problem.detail ?? problem.title ?? res.statusText,
      title: problem.title,
      status: res.status,
    });
  }
  if (json && typeof json === "object" && "data" in json) {
    return (json as { data: T }).data;
  }
  return json as T;
}

export function isMfaChallenge(
  resp: AuthTokenResponseDto,
): resp is AuthTokenResponseDto & { mfa_challenge_token: string } {
  return !!resp.mfa_required && !!resp.mfa_challenge_token;
}

/** Defensive string field picker for DTOs whose inner shape is app-owned. */
export function pickString(
  obj: unknown, keys: string[], fallback = "",
): string {
  if (!obj || typeof obj !== "object") return fallback;
  const rec = obj as Record<string, unknown>;
  for (const k of keys) {
    const v = rec[k];
    if (typeof v === "string" && v.trim()) return v;
  }
  return fallback;
}

export function maskPhone(phone: string): string {
  const digits = phone.replace(/\D/g, "");
  if (digits.length < 4) return phone;
  return `••• ••• ${digits.slice(-4)}`;
}

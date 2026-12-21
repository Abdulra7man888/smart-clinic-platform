import { cookies } from "next/headers";
import { NextResponse } from "next/server";

export const REFRESH_COOKIE_NAME = "sc_refresh_token";

export function apiBaseUrl(): string {
  return (
    process.env.API_INTERNAL_BASE_URL ||
    process.env.NEXT_PUBLIC_API_BASE_URL ||
    "http://localhost:8080/api/v1"
  );
}

/**
 * Proxies an auth endpoint returning `AuthTokenResponse`, strips `refresh_token`
 * from browser JSON, and stores it strictly in an HttpOnly SameSite=Lax cookie (Decision D3).
 */
export async function proxyAuthWithCookie(
  backendPath: string,
  payload: unknown,
  headers?: HeadersInit,
): Promise<NextResponse> {
  let upstream: Response;
  try {
    upstream = await fetch(`${apiBaseUrl()}${backendPath}`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        ...headers,
      },
      body: JSON.stringify(payload),
      cache: "no-store",
    });
  } catch {
    return NextResponse.json(
      {
        status: 503,
        code: "SERVICE_UNAVAILABLE",
        detail: "Authentication service is temporarily unreachable. Please retry shortly.",
      },
      { status: 503, headers: { "Content-Type": "application/problem+json" } },
    );
  }

  const text = await upstream.text();
  let json: Record<string, unknown> | null = null;
  try {
    json = text ? (JSON.parse(text) as Record<string, unknown>) : null;
  } catch {
    json = null;
  }

  if (!upstream.ok || !json) {
    return new NextResponse(text || JSON.stringify({ detail: "Upstream auth error" }), {
      status: upstream.status,
      headers: {
        "Content-Type": upstream.headers.get("content-type") || "application/problem+json",
      },
    });
  }

  const refreshToken = typeof json.refresh_token === "string" ? json.refresh_token : null;
  const sanitized = { ...json, refresh_token: null };

  const res = NextResponse.json(sanitized, { status: upstream.status });
  if (refreshToken) {
    const cookieStore = await cookies();
    cookieStore.set(REFRESH_COOKIE_NAME, refreshToken, {
      httpOnly: true,
      sameSite: "lax",
      secure: process.env.NODE_ENV === "production",
      path: "/",
      maxAge: 60 * 60 * 24 * 30,
    });
  }
  return res;
}

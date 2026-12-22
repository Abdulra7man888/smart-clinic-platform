import { cookies } from "next/headers";
import { NextRequest, NextResponse } from "next/server";
import { apiBaseUrl, REFRESH_COOKIE_NAME } from "../session/_shared";

const DEV_ACCOUNTS: Record<string, string> = {
  patient: "patient@alshifa.local",
  doctor: "dr.khalid@alshifa.local",
  nurse: "nurse@alshifa.local",
  receptionist: "reception@alshifa.local",
  billing: "billing@alshifa.local",
  admin: "admin@alshifa.local",
};

/**
 * Local-development-only one-click role switcher so every screen can be
 * visually inspected without manually signing in/out. Strictly disabled (404)
 * outside NODE_ENV === "development".
 */
export async function GET(req: NextRequest) {
  if (process.env.NODE_ENV !== "development") {
    return NextResponse.json({ error: "Not Found" }, { status: 404 });
  }

  const role = (req.nextUrl.searchParams.get("role") ?? "patient").toLowerCase();
  const rawTo = req.nextUrl.searchParams.get("to") ?? "/patient";
  const target = rawTo.startsWith("/") && !rawTo.startsWith("//") ? rawTo : "/patient";
  const cookieStore = await cookies();

  if (role === "guest") {
    cookieStore.delete(REFRESH_COOKIE_NAME);
    return NextResponse.redirect(new URL(target, req.url));
  }

  const identifier = DEV_ACCOUNTS[role];
  if (!identifier) {
    return NextResponse.json({ error: `Unknown role: ${role}` }, { status: 400 });
  }

  const upstream = await fetch(`${apiBaseUrl()}/auth/login`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      identifier,
      password: process.env.DEV_SEED_PASSWORD || "ClinicDemo!2026",
      device_name: "Dev Preview Switcher",
      device_type: "Web",
    }),
    cache: "no-store",
  });

  if (!upstream.ok) {
    const detail = await upstream.text();
    return NextResponse.json(
      { error: "Dev auto-login failed (is clinic-api running on :8080?)", detail },
      { status: 502 },
    );
  }

  const json = (await upstream.json()) as { refresh_token?: string };
  if (json.refresh_token) {
    cookieStore.set(REFRESH_COOKIE_NAME, json.refresh_token, {
      httpOnly: true,
      sameSite: "lax",
      secure: false,
      path: "/",
      maxAge: 60 * 60 * 24,
    });
  }

  return NextResponse.redirect(new URL(target, req.url));
}

import { NextRequest, NextResponse } from "next/server";
import { proxyAuthWithCookie } from "../_shared";

const ALLOWED_PATHS = new Set(["/auth/otp/verify", "/auth/mfa/verify", "/auth/sso/exchange"]);

export async function POST(req: NextRequest) {
  const body = (await req.json()) as { endpoint?: string; payload?: unknown };
  if (!body.endpoint || !ALLOWED_PATHS.has(body.endpoint)) {
    return NextResponse.json(
      { code: "VALIDATION_ERROR", detail: "Unsupported session exchange endpoint" },
      { status: 400 },
    );
  }
  const lang = req.headers.get("accept-language") || "en";
  return proxyAuthWithCookie(body.endpoint, body.payload ?? {}, { "Accept-Language": lang });
}

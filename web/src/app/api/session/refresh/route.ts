import { cookies } from "next/headers";
import { NextRequest, NextResponse } from "next/server";
import { REFRESH_COOKIE_NAME, proxyAuthWithCookie } from "../_shared";

export async function POST(req: NextRequest) {
  const cookieStore = await cookies();
  const token = cookieStore.get(REFRESH_COOKIE_NAME)?.value;
  if (!token) {
    return NextResponse.json(
      { code: "UNAUTHORIZED", detail: "No active session cookie" },
      { status: 401 },
    );
  }

  const lang = req.headers.get("accept-language") || "en";
  const res = await proxyAuthWithCookie("/auth/refresh", { refresh_token: token }, { "Accept-Language": lang });
  if (!res.ok) {
    cookieStore.delete(REFRESH_COOKIE_NAME);
  }
  return res;
}

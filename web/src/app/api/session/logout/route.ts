import { cookies } from "next/headers";
import { NextRequest, NextResponse } from "next/server";
import { REFRESH_COOKIE_NAME, apiBaseUrl } from "../_shared";

export async function POST(req: NextRequest) {
  const authHeader = req.headers.get("authorization");
  if (authHeader) {
    await fetch(`${apiBaseUrl()}/auth/logout`, {
      method: "POST",
      headers: { Authorization: authHeader },
      cache: "no-store",
    }).catch(() => undefined);
  }
  const cookieStore = await cookies();
  cookieStore.delete(REFRESH_COOKIE_NAME);
  return new NextResponse(null, { status: 204 });
}

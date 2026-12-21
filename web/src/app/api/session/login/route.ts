import { NextRequest } from "next/server";
import { proxyAuthWithCookie } from "../_shared";

export async function POST(req: NextRequest) {
  const body = await req.json();
  const lang = req.headers.get("accept-language") || "en";
  return proxyAuthWithCookie("/auth/login", body, { "Accept-Language": lang });
}

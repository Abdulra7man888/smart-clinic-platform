import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiClientError, apiRequest, type AuthTokenResponseDto } from "@/lib/api-client";

const originalFetch = globalThis.fetch;

afterEach(() => {
  globalThis.fetch = originalFetch;
  vi.restoreAllMocks();
});

describe("apiRequest auth refresh & RFC 7807 handling", () => {
  it("transparently refreshes once on 401 via /api/session/refresh and retries with new bearer token", async () => {
    const refreshedPayload: AuthTokenResponseDto = {
      mfa_required: false,
      mfa_challenge_token: null,
      access_token: "fresh-jwt-token",
      refresh_token: null,
      expires_in_seconds: 900,
      user: null,
    };

    const fetchMock = vi
      .fn()
      // 1st call: expired token -> 401
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ code: "TOKEN_EXPIRED", detail: "Access token expired" }), {
          status: 401,
          headers: { "Content-Type": "application/json" },
        }),
      )
      // 2nd call: BFF cookie refresh -> 200 with fresh access_token
      .mockResolvedValueOnce(
        new Response(JSON.stringify(refreshedPayload), {
          status: 200,
          headers: { "Content-Type": "application/json" },
        }),
      )
      // 3rd call: retried API request -> 200 OK with ETag & Break-Glass header
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ ok: true }), {
          status: 200,
          headers: {
            "Content-Type": "application/json",
            etag: 'W/"12345"',
            "x-break-glass-expires-at": "2026-12-22T01:00:00Z",
          },
        }),
      );
    globalThis.fetch = fetchMock as unknown as typeof fetch;

    const onTokenRefreshed = vi.fn();
    const res = await apiRequest<{ ok: boolean }>("/patients/p1", {
      ctx: {
        accessToken: "stale-jwt",
        locale: "ar",
        clinicId: "clinic-1",
        patientProfileId: "dep-1",
        breakGlassId: "bg-1",
        idempotencyKey: "idem-1",
      },
      onTokenRefreshed,
    });

    expect(res.data).toEqual({ ok: true });
    expect(res.etag).toBe('W/"12345"');
    expect(res.breakGlassExpiresAt).toBe("2026-12-22T01:00:00Z");
    expect(onTokenRefreshed).toHaveBeenCalledWith(refreshedPayload);
    expect(fetchMock).toHaveBeenCalledTimes(3);

    const retryCallHeaders = fetchMock.mock.calls[2][1]?.headers as Record<string, string>;
    expect(retryCallHeaders["Authorization"]).toBe("Bearer fresh-jwt-token");
    expect(retryCallHeaders["Accept-Language"]).toBe("ar");
    expect(retryCallHeaders["X-Clinic-Id"]).toBe("clinic-1");
    expect(retryCallHeaders["X-Patient-Profile-Id"]).toBe("dep-1");
    expect(retryCallHeaders["X-Break-Glass-Id"]).toBe("bg-1");
    expect(retryCallHeaders["Idempotency-Key"]).toBe("idem-1");
  });

  it("throws typed ApiClientError with RFC 7807 fields and does not loop infinitely on persistent 401", async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ code: "SESSION_REVOKED", detail: "Session revoked" }), {
          status: 401,
          headers: { "Content-Type": "application/json" },
        }),
      )
      .mockResolvedValueOnce(new Response(null, { status: 401 }));
    globalThis.fetch = fetchMock as unknown as typeof fetch;

    await expect(
      apiRequest("/users/me", {
        ctx: { accessToken: "revoked-jwt", locale: "en" },
        onTokenRefreshed: vi.fn(),
      }),
    ).rejects.toMatchObject({
      problem: {
        status: 401,
        code: "SESSION_REVOKED",
        detail: "Session revoked",
      },
    } satisfies Partial<ApiClientError>);

    expect(fetchMock).toHaveBeenCalledTimes(2);
  });
});

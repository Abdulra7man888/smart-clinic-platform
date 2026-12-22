import { describe, expect, it } from "vitest";
import { ApiClientError } from "@/lib/api-client";
import { humanizeApiError } from "@/lib/error-messages";

describe("humanizeApiError plain-language recovery", () => {
  it("maps 401 technical bearer error to friendly session-ended message in EN and AR", () => {
    const err = new ApiClientError({
      status: 401,
      code: "UNAUTHORIZED",
      detail: "unauthorized: Missing Bearer authorization token",
    });
    const en = humanizeApiError(err, "en");
    const ar = humanizeApiError(err, "ar");
    expect(en.title).toContain("session has ended");
    expect(en.recoveryAction).toBe("login");
    expect(en.detail).not.toContain("Bearer");
    expect(ar.actionLabel).toBe("تسجيل الدخول");
  });

  it("maps 409 conflict to slot/record conflict guidance", () => {
    const err = new ApiClientError({
      status: 409,
      code: "SLOT_CONFLICT",
      detail: "Slot already booked",
    });
    const res = humanizeApiError(err, "en");
    expect(res.variant).toBe("conflict");
    expect(res.recoveryAction).toBe("slots");
  });

  it("maps 403 break-glass eligible error to emergency access guidance", () => {
    const err = new ApiClientError({
      status: 403,
      code: "FORBIDDEN",
      detail: "Forbidden",
      break_glass_eligible: true,
    });
    const res = humanizeApiError(err, "en");
    expect(res.recoveryAction).toBe("breakGlass");
    expect(res.actionLabel).toContain("Emergency");
  });

  it("maps network offline TypeError to offline state", () => {
    const res = humanizeApiError(new TypeError("Failed to fetch"), "en");
    expect(res.variant).toBe("offline");
    expect(res.recoveryAction).toBe("retry");
  });
});

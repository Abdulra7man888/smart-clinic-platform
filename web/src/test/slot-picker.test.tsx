import React from "react";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { I18nProvider } from "@/lib/i18n";
import { SlotPicker } from "@/features/scheduling/SlotPicker";
import type { AvailableSlotDto } from "@/features/scheduling/types";

const mockApiRequest = vi.fn();

vi.mock("@/lib/api-client", async () => {
  const actual = await vi.importActual<typeof import("@/lib/api-client")>("@/lib/api-client");
  return {
    ...actual,
    apiRequest: (...args: unknown[]) => mockApiRequest(...args),
  };
});

const stableHeadersCtx = () => ({ accessToken: "tok", locale: "en" as const });
const stableApplyAuthResponse = vi.fn();

vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    headersCtx: stableHeadersCtx,
    applyAuthResponse: stableApplyAuthResponse,
  }),
}));

describe("SlotPicker", () => {
  beforeEach(() => {
    mockApiRequest.mockReset();
  });

  it("fetches available slots, displays branch timezone, and invokes onSelect", async () => {
    const sampleSlot: AvailableSlotDto = {
      start_at: "2026-12-25T06:00:00Z",
      end_at: "2026-12-25T06:20:00Z",
      buffer_end_at: "2026-12-25T06:25:00Z",
      visit_types: ["Video"],
    };
    mockApiRequest.mockResolvedValueOnce({
      data: {
        doctor_id: "doc-1",
        branch_id: "br-1",
        branch_timezone: "Asia/Riyadh",
        visit_type: "Video",
        slots: [sampleSlot],
      },
      etag: null,
      breakGlassExpiresAt: null,
    });

    const onSelect = vi.fn();
    const user = userEvent.setup();

    render(
      <I18nProvider>
        <SlotPicker
          doctorId="doc-1"
          branchId="br-1"
          visitType="Video"
          selectedStartAt={null}
          onSelect={onSelect}
        />
      </I18nProvider>,
    );

    await waitFor(() => {
      expect(screen.getByText(/Asia\/Riyadh/)).toBeInTheDocument();
    });

    const slotButton = screen.getByRole("button", { name: /–/ });
    await user.click(slotButton);
    expect(onSelect).toHaveBeenCalledWith(sampleSlot);
  });

  it("renders empty state when doctor has zero slots in window", async () => {
    mockApiRequest.mockResolvedValueOnce({
      data: {
        doctor_id: "doc-1",
        branch_id: "br-1",
        branch_timezone: "Asia/Riyadh",
        visit_type: "Video",
        slots: [],
      },
      etag: null,
      breakGlassExpiresAt: null,
    });

    render(
      <I18nProvider>
        <SlotPicker
          doctorId="doc-1"
          branchId="br-1"
          visitType="Video"
          selectedStartAt={null}
          onSelect={vi.fn()}
        />
      </I18nProvider>,
    );

    await waitFor(() => {
      expect(screen.getByText(/No open slots in this date window/)).toBeInTheDocument();
    });
  });

  it("renders critical error banner when slot fetch fails", async () => {
    mockApiRequest.mockRejectedValueOnce(new Error("network down"));

    render(
      <I18nProvider>
        <SlotPicker
          doctorId="doc-1"
          branchId="br-1"
          visitType="InPerson"
          selectedStartAt={null}
          onSelect={vi.fn()}
        />
      </I18nProvider>,
    );

    await waitFor(() => {
      expect(screen.getByText("Failed to load available slots")).toBeInTheDocument();
    });
  });
});

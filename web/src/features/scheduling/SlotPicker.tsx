"use client";

import React, { useCallback, useEffect, useMemo, useState } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { Banner, Button, StateView } from "@/ui/primitives";
import {
  addDaysIso,
  formatLocalTime,
  toIsoDate,
  type AvailableSlotDto,
  type AvailableSlotsResponseDto,
  type VisitType,
} from "./types";

export function SlotPicker({
  doctorId,
  branchId,
  visitType,
  selectedStartAt,
  onSelect,
  daysAhead = 7,
}: {
  doctorId: string;
  branchId: string;
  visitType: VisitType;
  selectedStartAt: string | null;
  onSelect: (slot: AvailableSlotDto) => void;
  daysAhead?: number;
}) {
  const { headersCtx, applyAuthResponse } = useAuth();
  const { locale, t } = useI18n();
  const [dateFrom, setDateFrom] = useState(() => toIsoDate(new Date()));
  const [branchTz, setBranchTz] = useState<string>("");
  const [slots, setSlots] = useState<AvailableSlotDto[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const dateTo = useMemo(() => addDaysIso(dateFrom, Math.max(1, daysAhead - 1)), [dateFrom, daysAhead]);

  const loadSlots = useCallback(async () => {
    if (!doctorId || !branchId) return;
    setLoading(true);
    setError(null);
    try {
      const params = new URLSearchParams({
        branch_id: branchId,
        visit_type: visitType,
        date_from: dateFrom,
        date_to: dateTo,
      });
      const res = await apiRequest<AvailableSlotsResponseDto>(
        `/discovery/doctors/${doctorId}/slots?${params.toString()}`,
        { ctx: headersCtx(), onTokenRefreshed: applyAuthResponse },
      );
      setBranchTz(res.data.branch_timezone);
      setSlots(res.data.slots);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : t("slots.loadError"));
      setSlots([]);
    } finally {
      setLoading(false);
    }
  }, [applyAuthResponse, branchId, dateFrom, dateTo, doctorId, headersCtx, t, visitType]);

  useEffect(() => {
    void loadSlots();
  }, [loadSlots]);

  const groupedByDay = useMemo(() => {
    const map = new Map<string, AvailableSlotDto[]>();
    const fmtLocale = locale === "ar" ? "ar-SA" : "en-US";
    for (const s of slots) {
      const dayKey = new Date(s.start_at).toLocaleDateString(fmtLocale, {
        weekday: "short",
        month: "short",
        day: "numeric",
      });
      const list = map.get(dayKey) ?? [];
      list.push(s);
      map.set(dayKey, list);
    }
    return Array.from(map.entries());
  }, [locale, slots]);

  return (
    <div style={{ display: "grid", gap: "0.85rem" }}>
      <div style={{ display: "flex", gap: "0.75rem", alignItems: "end", flexWrap: "wrap" }}>
        <label style={{ display: "flex", flexDirection: "column", gap: "0.3rem", fontSize: "0.85rem" }}>
          <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>
            {t("slots.startingDate")}
          </span>
          <input
            type="date"
            className="m3-input"
            value={dateFrom}
            onChange={(e) => setDateFrom(e.target.value)}
          />
        </label>
        <Button type="button" variant="tonal" onClick={() => setDateFrom(addDaysIso(dateFrom, -daysAhead))}>
          <ChevronLeft size={15} className="rtl-flip" /> {t("slots.prevDays")} {daysAhead}
          {t("common.daysShort")}
        </Button>
        <Button type="button" variant="tonal" onClick={() => setDateFrom(addDaysIso(dateFrom, daysAhead))}>
          {t("slots.nextDays")} {daysAhead}
          {t("common.daysShort")} <ChevronRight size={15} className="rtl-flip" />
        </Button>
        <Button type="button" variant="outlined" onClick={() => void loadSlots()} disabled={loading}>
          {t("slots.refresh")}
        </Button>
        {branchTz && (
          <span style={{ fontSize: "0.8rem", color: "var(--m3-on-surface-variant)" }}>
            {t("slots.branchTz")}: {branchTz} ({t("slots.localHint")})
          </span>
        )}
      </div>

      {error && <Banner tone="critical">{error}</Banner>}
      {loading && <StateView state="loading" title={t("slots.loading")} />}

      {!loading && !error && groupedByDay.length === 0 && (
        <StateView state="empty" title={t("slots.emptyTitle")} description={t("slots.emptyDesc")} />
      )}

      {!loading &&
        groupedByDay.map(([dayLabel, daySlots]) => (
          <div key={dayLabel} style={{ display: "grid", gap: "0.45rem" }}>
            <strong style={{ fontSize: "0.9rem" }}>{dayLabel}</strong>
            <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap" }}>
              {daySlots.map((slot) => {
                const isSelected = selectedStartAt === slot.start_at;
                return (
                  <Button
                    key={slot.start_at}
                    type="button"
                    variant={isSelected ? "filled" : "outlined"}
                    onClick={() => onSelect(slot)}
                  >
                    {formatLocalTime(slot.start_at)} – {formatLocalTime(slot.end_at)}
                  </Button>
                );
              })}
            </div>
          </div>
        ))}
    </div>
  );
}

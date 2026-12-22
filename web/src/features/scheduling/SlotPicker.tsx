"use client";
/**
 * SCR-012 & SCR-045 SlotPicker — M3 rebuild supporting both Batch 2
 * (selectedSlot/onSelectSlot) and legacy (selectedStartAt/onSelect) props.
 */
import { useEffect, useMemo, useState } from "react";
import { M3Chip, M3StateView } from "@/components/m3";
import { ApiClientError, apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { L } from "@/features/auth/auth-api";
import {
  addDaysIso,
  formatLocalTime,
  toIsoDate,
  type AvailableSlotDto,
  type AvailableSlotsResponseDto,
  type VisitType,
} from "./types";

export interface SlotPickerProps {
  doctorId: string;
  branchId?: string | null;
  visitType?: VisitType | string;
  selectedSlot?: AvailableSlotDto | null;
  selectedStartAt?: string | null;
  onSelectSlot?: (slot: AvailableSlotDto) => void;
  onSelect?: (slot: AvailableSlotDto) => void;
  onSlotsLoaded?: (slots: AvailableSlotDto[]) => void;
  branches?: Array<{ id: string; name?: string }>;
  onBranchChange?: (branchId: string) => void;
  visitTypes?: Array<VisitType | string>;
  onVisitTypeChange?: (visitType: VisitType | string) => void;
}

export function slotStart(s: AvailableSlotDto): string {
  return s.start_at;
}

export function slotEnd(s: AvailableSlotDto): string {
  return s.end_at;
}

export function extractSlots(
  resp: AvailableSlotsResponseDto | AvailableSlotDto[],
): AvailableSlotDto[] {
  return Array.isArray(resp) ? resp : (resp.slots ?? []);
}

export function SlotPicker(props: SlotPickerProps) {
  const {
    doctorId,
    branchId,
    visitType,
    selectedSlot,
    selectedStartAt,
    onSelectSlot,
    onSelect,
    onSlotsLoaded,
  } = props;
  const auth = useAuth();
  const { locale } = useI18n();
  const today = useMemo(() => toIsoDate(new Date()), []);
  const [date, setDate] = useState(today);
  const [slots, setSlots] = useState<AvailableSlotDto[]>([]);
  const [branchTz, setBranchTz] = useState("Asia/Riyadh");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const days = useMemo(() => Array.from({ length: 7 }, (_, i) => addDaysIso(today, i)), [today]);
  const handleSelect = onSelectSlot ?? onSelect;
  const activeStart = selectedSlot?.start_at ?? selectedStartAt ?? null;

  useEffect(() => {
    if (!doctorId || !branchId) {
      setSlots([]);
      setLoading(false);
      return;
    }
    let live = true;
    setLoading(true);
    setError(null);
    const q = new URLSearchParams({
      branch_id: branchId,
      date_from: date,
      date_to: addDaysIso(date, 6),
    });
    if (visitType) q.set("visit_type", String(visitType));
    apiRequest<AvailableSlotsResponseDto>(
      `/discovery/doctors/${doctorId}/slots?${q.toString()}`,
      { ctx: auth.headersCtx(), onTokenRefreshed: auth.applyAuthResponse },
    )
      .then(({ data }) => {
        if (!live) return;
        const list = extractSlots(data);
        if (data && !Array.isArray(data) && data.branch_timezone) {
          setBranchTz(data.branch_timezone);
        }
        setSlots(list);
        onSlotsLoaded?.(list);
      })
      .catch((e) => {
        if (live) {
          setError(
            e instanceof ApiClientError ? e.problem.detail : "Failed to load available slots",
          );
        }
      })
      .finally(() => {
        if (live) setLoading(false);
      });
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doctorId, branchId, visitType, date]);

  const dayLabel = (iso: string) =>
    new Intl.DateTimeFormat(locale === "ar" ? "ar-SA" : "en-GB", {
      weekday: "short",
      day: "numeric",
    }).format(new Date(`${iso}T12:00:00`));

  return (
    <div className="flex min-w-0 max-w-full flex-col gap-4">
      {props.branches && props.branches.length > 0 && (
        <div className="flex flex-wrap gap-2" role="group" aria-label={L(locale, "Branch", "الفرع")}>
          {props.branches.map((b) => (
            <M3Chip
              key={b.id}
              variant="filter"
              selected={branchId === b.id}
              onClick={() => props.onBranchChange?.(b.id)}
            >
              {b.name ?? b.id}
            </M3Chip>
          ))}
        </div>
      )}
      {props.visitTypes && props.visitTypes.length > 0 && (
        <div className="flex flex-wrap gap-2" role="group" aria-label={L(locale, "Visit type", "نوع الزيارة")}>
          {props.visitTypes.map((v) => (
            <M3Chip
              key={String(v)}
              variant="filter"
              selected={visitType === v}
              onClick={() => props.onVisitTypeChange?.(v)}
            >
              {String(v)}
            </M3Chip>
          ))}
        </div>
      )}
      <div
        className="flex min-w-0 max-w-full gap-2 overflow-x-auto pb-1"
        role="group"
        aria-label={L(locale, "Choose a date", "اختر التاريخ")}
      >
        {days.map((d) => (
          <M3Chip
            key={d}
            variant="filter"
            selected={date === d}
            onClick={() => setDate(d)}
            className="shrink-0"
          >
            {dayLabel(d)}
          </M3Chip>
        ))}
      </div>
      <p className="text-label-md uppercase text-on-surface-variant">
        {L(locale, `Branch timezone: ${branchTz}`, `توقيت الفرع: ${branchTz}`)}
      </p>
      {loading ? (
        <M3StateView variant="loading" title={L(locale, "Loading slots…", "جارٍ تحميل المواعيد…")} />
      ) : error ? (
        <M3StateView variant="error" title={error} />
      ) : slots.length === 0 ? (
        <M3StateView
          variant="empty"
          title={L(locale, "No open slots in this date window", "لا مواعيد متاحة في هذا النطاق")}
          description={L(locale, "Try another date or join the waitlist.", "جرّب تاريخًا آخر أو انضم لقائمة الانتظار.")}
        />
      ) : (
        <div className="grid min-w-0 grid-cols-2 gap-2 @min-[520px]:grid-cols-3">
          {slots.map((s, i) => {
            const selected = activeStart === s.start_at;
            return (
              <M3Chip
                key={`${s.start_at}-${i}`}
                variant="filter"
                selected={selected}
                onClick={() => handleSelect?.(s)}
                className="w-full justify-center"
              >
                {`${formatLocalTime(s.start_at)} – ${formatLocalTime(s.end_at)}`}
              </M3Chip>
            );
          })}
        </div>
      )}
    </div>
  );
}

export default SlotPicker;

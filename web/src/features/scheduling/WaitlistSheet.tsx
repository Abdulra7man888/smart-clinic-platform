"use client";
/** SCR-012 Sheet — Join Waitlist (Figma 157:1711 / dark 157:1724). */
import { useState } from "react";
import {
  M3BottomSheet, M3Button, M3SegmentedButton, M3TextField,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { L, errorMessage } from "@/features/auth/auth-api";
import { toIsoDate, type VisitType, type WaitlistEntryDto } from "./types";

export interface WaitlistSheetProps {
  open: boolean; onClose: () => void;
  clinicId?: string | null; branchId?: string | null; doctorId: string;
  doctorName?: string; defaultVisitType?: VisitType | string;
  onJoined?: (entry: WaitlistEntryDto) => void;
}
export function WaitlistSheet(props: WaitlistSheetProps) {
  const auth = useAuth(); const { locale } = useI18n();
  const [visitType, setVisitType] = useState<string>(
    String(props.defaultVisitType ?? "Video"));
  const [from, setFrom] = useState(toIsoDate(new Date()));
  const [to, setTo] = useState("");
  const [window_, setWindow] = useState("Any");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState(false);
  async function submit() {
    setBusy(true); setError(null);
    try {
      const { data } = await apiRequest<WaitlistEntryDto>("/waitlist", {
        method: "POST", ctx: auth.headersCtx(),
        body: {
          clinic_id: props.clinicId ?? auth.activeClinicId,
          branch_id: props.branchId ?? null,
          doctor_id: props.doctorId,
          preferred_visit_type: visitType,
          preferred_date_from: from,
          preferred_date_to: to || from,
          preferred_time_window: window_,
        },
      });
      setDone(true); props.onJoined?.(data);
    } catch (e) { setError(errorMessage(e, locale)); }
    finally { setBusy(false); }
  }
  return (
    <M3BottomSheet open={props.open} onClose={props.onClose}
      title={L(locale, "Join Waitlist", "الانضمام لقائمة الانتظار")}>
      <div className="flex flex-col gap-4">
        {props.doctorName && <p className="text-body-md text-on-surface-variant">
          {props.doctorName}</p>}
        {done ? (
          <>
            <p className="text-body-lg text-on-surface">
              {L(locale, "You're on the waitlist. We'll notify you when a slot opens.",
                "أنت الآن في قائمة الانتظار. سنعلمك عند توفر موعد.")}</p>
            <M3Button fullWidth onClick={props.onClose}>
              {L(locale, "Done", "تم")}</M3Button>
          </>
        ) : (
          <>
            <M3SegmentedButton ariaLabel={L(locale, "Visit type", "نوع الزيارة")}
              value={visitType} onChange={(v) => setVisitType(String(v))}
              segments={[
                { value: "Video", label: L(locale, "Video", "مرئي") },
                { value: "InClinic", label: L(locale, "In-Clinic", "حضوري") },
                { value: "Audio", label: L(locale, "Audio", "صوتي") },
              ]} />
            <div className="grid grid-cols-1 gap-3 @min-[380px]:grid-cols-2">
              <M3TextField label={L(locale, "From date", "من تاريخ")} type="date"
                value={from} onChange={(e) => setFrom(e.target.value)} />
              <M3TextField label={L(locale, "To date", "إلى تاريخ")} type="date"
                value={to} onChange={(e) => setTo(e.target.value)} />
            </div>
            <M3SegmentedButton ariaLabel={L(locale, "Preferred time", "الوقت المفضل")}
              value={window_} onChange={(v) => setWindow(String(v))}
              segments={[
                { value: "Any", label: L(locale, "Any time", "أي وقت") },
                { value: "Morning", label: L(locale, "Morning", "صباحًا") },
                { value: "Afternoon", label: L(locale, "Afternoon", "ظهرًا") },
                { value: "Evening", label: L(locale, "Evening", "مساءً") },
              ]} />
            {error && <p role="alert" className="text-body-md text-error">{error}</p>}
            <div className="flex gap-3">
              <M3Button variant="outlined" fullWidth onClick={props.onClose}>
                {L(locale, "Cancel", "إلغاء")}</M3Button>
              <M3Button fullWidth loading={busy} onClick={() => void submit()}>
                {L(locale, "Submit", "إرسال")}</M3Button>
            </div>
          </>
        )}
      </div>
    </M3BottomSheet>
  );
}
export default WaitlistSheet;

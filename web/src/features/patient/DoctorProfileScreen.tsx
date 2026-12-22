"use client";
/** SCR-012 Doctor Profile & Slot Picker (Figma 67:2485 / 66:2609). */
import { useState } from "react";
import { useRouter } from "next/navigation";
import { M3Button, M3Card, M3Chip, M3Icon } from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import type {
  AvailableSlotDto, DoctorDetailDiscoveryDto, ReviewDto, VisitType,
} from "@/features/scheduling/types";
import { SlotPicker, slotEnd, slotStart } from "@/features/scheduling/SlotPicker";
import { WaitlistSheet } from "@/features/scheduling/WaitlistSheet";
import { L, LoadingOrError, initials, money, pickNum, useLoad } from "./patient-shared";
import { doctorName } from "./DoctorsScreen";

export function DoctorProfileScreen({ doctorId, initialDoctor }: {
  doctorId: string; initialDoctor?: DoctorDetailDiscoveryDto;
}) {
  const auth = useAuth(); const { locale } = useI18n(); const router = useRouter();
  const { data: doctor, error, loading, reload } = useLoad(async () => {
    const { data } = await apiRequest<DoctorDetailDiscoveryDto>(
      `/discovery/doctors/${doctorId}`, { ctx: auth.headersCtx() });
    return data;
  }, [doctorId], initialDoctor);
  const { data: reviews } = useLoad<ReviewDto[]>(async () => {
    const { data } = await apiRequest<{ data: ReviewDto[] }>(
      `/discovery/doctors/${doctorId}/reviews?limit=10`, { ctx: auth.headersCtx() });
    return data.data ?? [];
  }, [doctorId], []);
  const [branchId, setBranchId] = useState<string | null>(null);
  const [visitType, setVisitType] = useState<VisitType | string>("Video");
  const [slot, setSlot] = useState<AvailableSlotDto | null>(null);
  const [waitlistOpen, setWaitlistOpen] = useState(false);
  const branches = doctor?.branches ?? [];
  const activeBranch = branchId ?? branches[0]?.id ?? null;
  const activeBranchObj = branches.find((b) => b.id === activeBranch) ?? branches[0];
  const baseFee = doctor?.starting_fee ?? pickNum(doctor, ["consultation_fee", "fee", "price"]) ?? 0;
  const prices: Array<{ visit_type: VisitType; price: number; currency?: string }> = (
    ["Video", "InPerson", "AudioOnly"] as const
  ).map((v) => ({ visit_type: v, price: baseFee, currency: doctor?.currency }));
  function proceed() {
    if (!doctor || !slot) return;
    const q = new URLSearchParams({
      clinicId: activeBranchObj?.clinic_id ?? doctor.primary_clinic_id ?? auth.activeClinicId ?? "",
      branchId: activeBranch ?? "",
      doctorId: doctor.id,
      doctorName: doctorName(doctor, locale),
      branchName: activeBranchObj?.name ?? "",
      visitType: String(visitType),
      startAt: slotStart(slot) ?? "",
      endAt: slotEnd(slot) ?? "",
      departmentId: doctor.departments?.[0]?.id ?? "",
      fee: String(baseFee),
    });
    router.push(`/patient/checkout?${q.toString()}`);
  }
  return (
    <div className="flex flex-col gap-4">
      <LoadingOrError loading={loading && !doctor} error={error} onRetry={() => void reload()} />
      {doctor && (
        <>
          <M3Card variant="elevated" className="p-5">
            <div className="flex gap-4">
              <div aria-hidden className="flex size-16 shrink-0 items-center justify-center rounded-m3-full bg-primary-container text-title-lg text-on-primary-container">
                {initials(doctorName(doctor, locale))}</div>
              <div className="min-w-0">
                <h1 className="text-headline-sm text-on-surface">{doctorName(doctor, locale)}</h1>
                <p className="text-body-md text-on-surface-variant">
                  {[
                    (locale === "ar" ? doctor.departments?.[0]?.name_ar : undefined) ?? doctor.departments?.[0]?.name,
                    (locale === "ar" ? activeBranchObj?.name_ar : undefined) ?? activeBranchObj?.name,
                  ].filter(Boolean).join(" · ")}</p>
                <p className="mt-1 flex flex-wrap gap-3 text-body-sm text-on-surface-variant">
                  {doctor.average_rating !== undefined && (
                    <span className="inline-flex items-center gap-1">
                      <M3Icon name="star" size={16} className="text-warning" />
                      {doctor.average_rating.toFixed(1)}
                      {doctor.review_count ? ` (${doctor.review_count})` : ""}</span>)}
                  {doctor.years_of_experience !== undefined && <span>
                    {doctor.years_of_experience} {L(locale, "yrs experience", "سنة خبرة")}</span>}
                  {doctor.license_number && <span>{doctor.license_issuing_authority || "SCFHS"} {doctor.license_number}</span>}
                </p>
                {(locale === "ar" ? doctor.bio_ar ?? doctor.bio : doctor.bio) && (
                  <p className="mt-2 text-body-md text-on-surface">
                    {locale === "ar" ? (doctor.bio_ar ?? doctor.bio) : doctor.bio}
                  </p>
                )}
                {doctor.languages?.length ? <p className="text-body-sm text-on-surface-variant">
                  {doctor.languages.join(" · ")}</p> : null}
              </div>
            </div>
            <div className="mt-4 flex flex-wrap gap-2">
              {prices.map((p) => (
                <M3Chip key={String(p.visit_type)} variant="filter"
                  selected={visitType === p.visit_type}
                  onClick={() => { setVisitType(p.visit_type); setSlot(null); }}>
                  {String(p.visit_type)} · {money(p.price, locale, p.currency)}
                </M3Chip>
              ))}
            </div>
          </M3Card>
          <M3Card variant="outlined" className="p-5">
            <h2 className="mb-4 text-title-md text-on-surface">
              {L(locale, "Choose a time", "اختر الوقت")}</h2>
            <SlotPicker doctorId={doctorId} branchId={activeBranch}
              visitType={visitType} selectedSlot={slot} onSelectSlot={setSlot}
              branches={branches} onBranchChange={(id) => { setBranchId(id); setSlot(null); }} />
            <div className="mt-4 flex flex-wrap items-center gap-3">
              <M3Button disabled={!slot} onClick={proceed}>
                {slot ? `${L(locale, "Continue", "متابعة")} · ${new Date(slotStart(slot) ?? "").toLocaleTimeString(locale === "ar" ? "ar-SA" : "en-GB", { hour: "numeric", minute: "2-digit" })}`
                  : L(locale, "Select a slot to continue", "اختر موعدًا للمتابعة")}
              </M3Button>
              <M3Button variant="text" onClick={() => setWaitlistOpen(true)}>
                {L(locale, "Join Waitlist", "الانضمام لقائمة الانتظار")}</M3Button>
            </div>
          </M3Card>
          {!!reviews?.length && (
            <M3Card variant="filled" className="p-5">
              <h2 className="text-title-md text-on-surface">
                {L(locale, "Patient reviews", "تقييمات المرضى")}</h2>
              <ul className="mt-3 flex flex-col gap-3">
                {reviews.map((r) => (
                  <li key={r.id} className="text-body-md text-on-surface">
                    <span className="inline-flex items-center gap-1 text-on-surface-variant">
                      <M3Icon name="star" size={16} className="text-warning" />
                      {r.rating ?? "—"} · {r.patient_display_name ?? L(locale, "Patient", "مريض")}</span>
                    {r.comment && <p>{r.comment}</p>}
                  </li>
                ))}
              </ul>
            </M3Card>
          )}
          <WaitlistSheet open={waitlistOpen} onClose={() => setWaitlistOpen(false)}
            clinicId={activeBranchObj?.clinic_id ?? doctor.primary_clinic_id} branchId={activeBranch} doctorId={doctorId}
            doctorName={doctorName(doctor, locale)} defaultVisitType={visitType} />
        </>
      )}
    </div>
  );
}
export default DoctorProfileScreen;

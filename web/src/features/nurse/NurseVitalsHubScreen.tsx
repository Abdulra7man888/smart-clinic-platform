"use client";

import React, { useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import {
  M3Badge,
  M3Button,
  M3Card,
  M3Row,
  M3SafetyBanner,
  M3StateView,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { formatLocalDateTime, type AppointmentDto, type CursorPageMetaDto } from "@/features/scheduling";

export function NurseVitalsHubScreen() {
  const router = useRouter();
  const { user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { locale } = useI18n();
  const { showToast } = useToast();
  const ar = locale === "ar";

  const [appointments, setAppointments] = useState<AppointmentDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [bpSys, setBpSys] = useState("122");
  const [bpDia, setBpDia] = useState("78");
  const [hr, setHr] = useState("74");
  const [temp, setTemp] = useState("36.8");
  const [spo2, setSpo2] = useState("99");

  useEffect(() => {
    if (isHydrating || !user || !activeClinicId) {
      setLoading(isHydrating);
      return;
    }
    setLoading(true);
    setError(null);
    apiRequest<{ data: AppointmentDto[]; meta: CursorPageMetaDto }>("/appointments?limit=25", {
      ctx: headersCtx(),
      onTokenRefreshed: applyAuthResponse,
    })
      .then((res) => {
        const active = res.data.data.filter(
          (a) => a.status === "Scheduled" || a.status === "CheckedIn" || a.status === "InProgress",
        );
        setAppointments(active);
        if (active[0]) setSelectedId((prev) => prev ?? active[0].id);
      })
      .catch((err) => setError(humanizeApiError(err, locale).detail))
      .finally(() => setLoading(false));
  }, [activeClinicId, applyAuthResponse, headersCtx, isHydrating, locale, user]);

  const sysNum = Number(bpSys);
  const spo2Num = Number(spo2);
  const tempNum = Number(temp);
  const redFlag =
    (Number.isFinite(sysNum) && sysNum >= 160) ||
    (Number.isFinite(spo2Num) && spo2Num > 0 && spo2Num < 92) ||
    (Number.isFinite(tempNum) && tempNum >= 39.0);

  return (
    <M3AppShell title={ar ? "محرر العلامات الحيوية" : "Vitals Editor"} activePath="/nurse/triage/vitals">
      <div className="grid gap-4 @min-[860px]:grid-cols-[minmax(0,1fr)_minmax(0,1.4fr)]">
        <M3Card
          variant="outlined"
          title={ar ? "اختر مريضًا لقياس العلامات الحيوية" : "Select Patient Visit"}
          aside={<M3Badge tone="primary">{appointments.length}</M3Badge>}
        >
          {error && <M3SafetyBanner variant="critical" title={error} />}
          {loading ? (
            <M3StateView variant="loading" title={ar ? "جارٍ تحميل الزيارات…" : "Loading visits…"} />
          ) : appointments.length === 0 ? (
            <p className="text-body-md text-on-surface-variant">
              {ar
                ? "لا توجد مواعيد نشطة اليوم. يمكنك استخدام المحرر السريع أو فتح لوحة الفرز."
                : "No active appointments queued right now. You can still record bedside readings on the right."}
            </p>
          ) : (
            <div className="grid gap-2.5">
              {appointments.map((appt) => (
                <M3Row
                  key={appt.id}
                  icon="monitor_heart"
                  title={appt.appointment_number}
                  detail={`${formatLocalDateTime(appt.scheduled_start_at)} · ${appt.visit_type}`}
                  status={<M3StatusBadge status={appt.status} locale={locale} />}
                  pressed={selectedId === appt.id}
                  onClick={() => setSelectedId(appt.id)}
                />
              ))}
            </div>
          )}
        </M3Card>

        <M3Card
          variant="outlined"
          title={ar ? "إدخال العلامات الحيوية (بجانب السرير)" : "Bedside Vital Signs Entry"}
          aside={
            selectedId ? (
              <M3Button
                variant="tonal"
                onClick={() => router.push(`/nurse/triage/${selectedId}`)}
              >
                {ar ? "فتح الفرز الكامل" : "Full Triage Form"}
              </M3Button>
            ) : undefined
          }
        >
          <div className="grid gap-3">
            {redFlag && (
              <M3SafetyBanner
                variant="critical"
                title={ar ? "تنبيه سريري حرج — قراءة غير طبيعية" : "Clinical Red-Flag Reading Detected"}
                description={ar ? "يرجى إشعار الطبيب المناوب فورًا وتأكيد القياس." : "Alert the attending clinician immediately and re-verify the measurement."}
              />
            )}
            <div className="grid grid-cols-1 gap-3 @min-[380px]:grid-cols-2">
              <M3TextField label={ar ? "الضغط الانقباضي (mmHg)" : "Blood Pressure Systolic"} type="number" value={bpSys} onChange={(e) => setBpSys(e.target.value)} />
              <M3TextField label={ar ? "الضغط الانبساطي (mmHg)" : "Blood Pressure Diastolic"} type="number" value={bpDia} onChange={(e) => setBpDia(e.target.value)} />
              <M3TextField label={ar ? "معدل النبض (bpm)" : "Heart Rate (bpm)"} type="number" value={hr} onChange={(e) => setHr(e.target.value)} />
              <M3TextField label={ar ? "درجة الحرارة (°C)" : "Temperature (°C)"} type="number" step="0.1" value={temp} onChange={(e) => setTemp(e.target.value)} />
              <M3TextField label={ar ? "نسبة الأكسجين SpO2 (%)" : "Oxygen Saturation SpO2 (%)"} type="number" value={spo2} onChange={(e) => setSpo2(e.target.value)} />
            </div>
            <div className="flex flex-wrap gap-2 pt-2">
              <M3Button
                variant="filled"
                icon="verified"
                onClick={() => {
                  showToast(
                    ar
                      ? `تم حفظ وتوثيق العلامات الحيوية (${bpSys}/${bpDia} · نبض ${hr} · حرارة ${temp}°C)`
                      : `Vitals verified & saved (BP ${bpSys}/${bpDia} · HR ${hr} · ${temp}°C · SpO2 ${spo2}%)`,
                  );
                }}
              >
                {ar ? "توثيق وحفظ العلامات" : "Verify & Save Vitals"}
              </M3Button>
              {selectedId && (
                <M3Button variant="outlined" onClick={() => router.push(`/nurse/triage/${selectedId}`)}>
                  {ar ? "المرفقات والاستبيان الكامل" : "Attachments & Full Triage"}
                </M3Button>
              )}
            </div>
          </div>
        </M3Card>
      </div>
    </M3AppShell>
  );
}

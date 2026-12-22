"use client";

/**
 * SCR-007 Forbidden & Clinician Break-Glass (/forbidden) — Figma
 * 63:1434/63:2278 (clinician), 63:1476/63:2310 (403), emergency dialog
 * 63:1707/63:2490. Clinician flow: POST /compliance/break-glass/lookup
 * {mrn, national_id_value}, then POST /compliance/break-glass
 * {patient_id, clinical_justification} (min 15 chars) ->
 * setActiveBreakGlass + Emergency Access Active dialog -> chart.
 */
import { useEffect, useState, type FormEvent } from "react";
import { useRouter } from "next/navigation";
import {
  M3AppShell, M3Button, M3Card, M3Chip, M3Dialog, M3Icon,
  M3SafetyBanner, M3TextField,
} from "@/components/m3";
import {
  apiRequest, type BreakGlassEventDto,
} from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AuthHeading, M3AuthFrame } from "./M3AuthFrame";
import { L, errorMessage } from "./auth-api";

interface LookupResult {
  patient_id: string;
  mrn?: string;
  patient_initials?: string;
  has_care_relationship?: boolean;
}

export function isClinician(role: string | undefined): boolean {
  return role === "Doctor" || role === "Nurse";
}

function Forbidden403() {
  const { locale } = useI18n();
  const auth = useAuth();
  const router = useRouter();
  return (
    <M3AuthFrame>
      <div className="flex flex-col items-center gap-3 pt-8 text-center">
        <span className="grid size-20 place-items-center rounded-m3-full bg-error-container text-on-error-container">
          <M3Icon name="lock" size={40} />
        </span>
        <h1 className="text-headline-sm text-on-surface">
          {L(locale, "Access Restricted (403)", "الوصول مقيّد (403)")}
        </h1>
        <p className="max-w-[420px] text-body-md text-on-surface-variant">
          {L(locale,
            "Only assigned clinicians can open this patient chart. If you believe this is an error, contact your clinic administrator.",
            "يمكن فقط للأطباء والممرضين المعيّنين فتح ملف هذا المريض. إذا كنت تعتقد أن هذا خطأ، تواصل مع مسؤول العيادة.")}
        </p>
        {auth.user && (
          <M3Chip variant="neutral" icon="person">
            {L(locale, `Role: ${auth.user.role}`, `الدور: ${auth.user.role}`)}
          </M3Chip>
        )}
        <M3Button className="mt-2" trailingIcon="arrow_forward"
          onClick={() =>
            router.push(auth.workspaceHomeForRole(auth.user?.role))}>
          {L(locale, "Return to My Workspace", "عودة إلى مساحة عملي")}
        </M3Button>
      </div>
    </M3AuthFrame>
  );
}

function BreakGlassFlow() {
  const { locale } = useI18n();
  const auth = useAuth();
  const router = useRouter();
  const [step, setStep] = useState<1 | 2>(1);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [mrn, setMrn] = useState("");
  const [nationalId, setNationalId] = useState("");
  const [patient, setPatient] = useState<LookupResult | null>(null);
  const [justification, setJustification] = useState("");
  const [event, setEvent] = useState<BreakGlassEventDto | null>(null);
  const [remaining, setRemaining] = useState("");

  useEffect(() => {
    if (!event) return;
    const tick = () => {
      const ms = new Date(event.expires_at).getTime() - Date.now();
      if (ms <= 0) { setRemaining("0:00"); return; }
      const m = Math.floor(ms / 60000);
      const s = String(Math.floor((ms % 60000) / 1000)).padStart(2, "0");
      setRemaining(`${m}:${s}`);
    };
    tick();
    const t = setInterval(tick, 1000);
    return () => clearInterval(t);
  }, [event]);

  async function onLookup(e: FormEvent) {
    e.preventDefault();
    setBusy(true); setError(null);
    try {
      const { data } = await apiRequest<LookupResult>(
        "/compliance/break-glass/lookup",
        { method: "POST", ctx: auth.headersCtx(),
          body: {
            mrn: mrn.trim() || null,
            national_id_value: nationalId.trim() || null,
          } },
      );
      setPatient(data);
      setStep(2);
    } catch (err) {
      setError(errorMessage(err, locale));
    } finally { setBusy(false); }
  }

  async function onActivate(e: FormEvent) {
    e.preventDefault();
    if (!patient || justification.trim().length < 15) return;
    setBusy(true); setError(null);
    try {
      const { data } = await apiRequest<BreakGlassEventDto>(
        "/compliance/break-glass",
        { method: "POST", ctx: auth.headersCtx(),
          body: {
            patient_id: patient.patient_id,
            clinical_justification: justification.trim(),
          } },
      );
      auth.setActiveBreakGlass({
        id: data.id, patientId: data.patient_id, expiresAt: data.expires_at,
      });
      setEvent(data);
    } catch (err) {
      setError(errorMessage(err, locale));
    } finally { setBusy(false); }
  }

  const content = (
    <div className="mx-auto flex w-full max-w-[640px] flex-col gap-4 px-5 py-6">
      <AuthHeading
        chip={<M3Chip variant="error" icon="shield">
          {L(locale, "Care Team Only", "لفريق الرعاية فقط")}
        </M3Chip>}
        title={L(locale, "Emergency Access", "الوصول الطارئ")}
        subtitle={L(locale,
          "30 min · Logged — break-glass access is audited and time-limited.",
          "30 دقيقة · مسجّل — الوصول الطارئ خاضع للتدقيق ومحدد بوقت.")}
      />
      {error && <M3SafetyBanner variant="critical" title={error} />}
      {step === 1 ? (
        <form onSubmit={onLookup} className="flex flex-col gap-4">
          <M3TextField
            label={L(locale, "Medical Record Number (MRN)",
              "رقم الملف الطبي")}
            leadingIcon="folder"
            value={mrn} onChange={(e) => setMrn(e.target.value)}
          />
          <M3TextField
            label={L(locale, "Or National ID / Iqama", "أو الهوية / الإقامة")}
            leadingIcon="verified" inputMode="numeric"
            value={nationalId}
            onChange={(e) => setNationalId(e.target.value)}
          />
          <M3Button type="submit" fullWidth loading={busy} icon="search"
            disabled={!mrn.trim() && !nationalId.trim()}>
            {L(locale, "Look Up Patient", "بحث عن المريض")}
          </M3Button>
        </form>
      ) : (
        <form onSubmit={onActivate} className="flex flex-col gap-4">
          {patient && (
            <M3Card variant="outlined" className="p-4">
              <div className="flex items-center gap-3">
                <span className="grid size-12 place-items-center rounded-m3-full bg-primary-container text-title-md text-on-primary-container">
                  {patient.patient_initials ?? "—"}
                </span>
                <div>
                  <p className="text-title-md text-on-surface">
                    {patient.patient_initials ?? patient.patient_id}
                  </p>
                  <p className="text-body-sm text-on-surface-variant">
                    {`MRN ${patient.mrn ?? mrn}`}
                    {patient.has_care_relationship
                      ? L(locale, " · Care relationship on file",
                          " · علاقة رعاية مسجلة")
                      : L(locale, " · No care relationship",
                          " · لا توجد علاقة رعاية")}
                  </p>
                </div>
              </div>
            </M3Card>
          )}
          <div>
            <label htmlFor="bg-justification"
              className="text-label-lg text-on-surface-variant">
              {L(locale, "Clinical Reason", "السبب السريري")}
            </label>
            <textarea
              id="bg-justification" rows={4} required minLength={15}
              value={justification}
              onChange={(e) => setJustification(e.target.value)}
              placeholder={L(locale,
                "e.g. ER Bay 2 acute chest pain handoff — need allergy & stent history",
                "مثال: تسليم حالة ألم صدر حاد — أحتاج تاريخ الحساسية والدعامات")}
              className="mt-1 w-full rounded-m3-xs border border-outline bg-transparent p-4 text-body-lg text-on-surface caret-primary outline-none focus:border-2 focus:border-primary"
            />
            <p className="pt-1 text-body-sm text-on-surface-variant">
              {L(locale,
                `${justification.trim().length}/15 characters minimum`,
                `${justification.trim().length}/15 حرفًا كحد أدنى`)}
            </p>
          </div>
          <M3Button type="submit" fullWidth variant="destructive"
            loading={busy} disabled={justification.trim().length < 15}
            icon="lock">
            {L(locale, "Unlock Chart (30 min)", "فتح الملف (30 دقيقة)")}
          </M3Button>
          <M3Button variant="text" onClick={() => setStep(1)}>
            {L(locale, "Back to Lookup", "عودة إلى البحث")}
          </M3Button>
        </form>
      )}
      <M3Button variant="text"
        onClick={() => router.push(auth.workspaceHomeForRole(auth.user?.role))}>
        {L(locale, "Return to My Patients", "عودة إلى مرضاي")}
      </M3Button>
      <M3Dialog
        open={!!event}
        onClose={() => setEvent(null)}
        icon="shield"
        title={L(locale, "Emergency Access Active", "الوصول الطارئ مفعّل")}
        confirmLabel={L(locale, "Open Patient Chart", "فتح ملف المريض")}
        cancelLabel={L(locale, "Keep Open", "إبقاؤه مفتوحًا")}
        onConfirm={() => {
          if (event) router.push(`/doctor/patients/${event.patient_id}/chart`);
        }}
      >
        <div className="flex flex-col gap-3">
          <M3SafetyBanner
            variant="breakGlass"
            title={L(locale,
              `Access expires in ${remaining || "30:00"}`,
              `ينتهي الوصول خلال ${remaining || "30:00"}`)}
            description={L(locale,
              "This session is logged and audited. End it as soon as you are done.",
              "هذه الجلسة مسجّلة وخاضعة للتدقيق. أنهِها فور الانتهاء.")}
          />
          <M3Button variant="outlined" fullWidth
            onClick={async () => {
              await auth.revokeBreakGlass();
              auth.setActiveBreakGlass(null);
              setEvent(null);
            }}>
            {L(locale, "End Session", "إنهاء الجلسة")}
          </M3Button>
        </div>
      </M3Dialog>
    </div>
  );

  return auth.user ? (
    <M3AppShell title={L(locale, "Emergency Access", "الوصول الطارئ")}
      activePath="/forbidden">
      {content}
    </M3AppShell>
  ) : (
    <M3AuthFrame wide>{content}</M3AuthFrame>
  );
}

export function ForbiddenScreen() {
  const auth = useAuth();
  return isClinician(auth.user?.role) ? <BreakGlassFlow /> : <Forbidden403 />;
}

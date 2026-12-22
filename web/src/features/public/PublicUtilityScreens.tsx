"use client";

import React, { useState } from "react";
import Link from "next/link";
import {
  M3Badge,
  M3BrandMark,
  M3Button,
  M3Card,
  M3Icon,
  M3Row,
  M3SafetyBanner,
  M3SegmentedButton,
  M3StatusBadge,
  M3Switch,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { useI18n } from "@/lib/i18n";

export function VerifyRxScreen({ qrHash }: { qrHash: string }) {
  const { locale, toggleLocale } = useI18n();
  const ar = locale === "ar";
  const [code, setCode] = useState(qrHash === "demo" ? "RX-2026-9941-KSA" : qrHash);
  const [dispensed, setDispensed] = useState(false);

  const isRevoked = code.toLowerCase().includes("revoked");
  const isExpired = code.toLowerCase().includes("expired");

  return (
    <main className="min-h-dvh bg-surface px-4 py-8 text-on-surface">
      <div className="mx-auto grid max-w-[640px] gap-4">
        <div className="flex items-center justify-between gap-3">
          <M3BrandMark
            title={ar ? "عيادات الشفاء" : "Al-Shifa"}
            subtitle={ar ? "التحقق من الوصفة الطبية" : "Pharmacist Prescription Verification"}
          />
          <M3Button variant="neutral" icon="language" onClick={toggleLocale}>
            {ar ? "English" : "العربية"}
          </M3Button>
        </div>

        <M3Card variant="outlined" className="grid gap-4 p-5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h1 className="text-title-lg text-on-surface">
              {ar ? "التحقق من رمز الوصفة (QR)" : "Verify Prescription QR"}
            </h1>
            <M3StatusBadge
              status={isRevoked ? "Revoked" : isExpired ? "Expired" : "Active"}
              locale={locale}
            />
          </div>

          <M3TextField
            label={ar ? "رمز التحقق / رقم الوصفة" : "Prescription QR Hash or Code"}
            leadingIcon="qr_code"
            value={code}
            onChange={(e) => {
              setCode(e.target.value);
              setDispensed(false);
            }}
          />

          {isRevoked ? (
            <M3SafetyBanner
              variant="critical"
              title={ar ? "وصفة ملغاة — لا يُصرف الدواء" : "Prescription Revoked — Do Not Dispense"}
              description={
                ar
                  ? "أُلغيت هذه الوصفة من قبل الطبيب المعالج وسُجّلت في سجل التدقيق."
                  : "This e-prescription was revoked by the prescribing clinician. Do not dispense."
              }
            />
          ) : isExpired ? (
            <M3SafetyBanner
              variant="warning"
              title={ar ? "انتهت صلاحية الوصفة" : "Prescription Expired"}
              description={
                ar
                  ? "انتهت صلاحية هذه الوصفة ويلزم تجديدها من الطبيب."
                  : "Validity window has ended. Please ask the patient to request a refill."
              }
            />
          ) : (
            <div className="grid gap-2.5">
              <M3Row
                icon="verified"
                title={ar ? "توقيع رقمي صالح (SCFHS)" : "Valid Digital Signature (SCFHS)"}
                detail={ar ? "د. عمر حسن · استشاري أمراض القلب · ترخيص 14-RM-8821" : "Dr. Omar Hassan · Cardiology · License 14-RM-8821"}
              />
              <M3Row
                icon="medication"
                title="Atorvastatin 20 mg · 1 tablet nightly (30 days)"
                detail={ar ? "المريض: سارة المنصور · الصلاحية: ٣٠ يومًا" : "Patient: Sara Al-Mansour · Refills remaining: 2"}
              />
              <M3Row
                icon="shield"
                title={ar ? "حالة الصرف" : "Dispense Status"}
                detail={
                  dispensed
                    ? ar
                      ? "تم تسجيل صرف الوصفة في الصيدلية الآن."
                      : "Marked dispensed by verifying pharmacist."
                    : ar
                      ? "جاهزة للصرف بعد مطابقة الهوية."
                      : "Ready to dispense after patient ID match."
                }
                status={<M3StatusBadge status={dispensed ? "Completed" : "Active"} locale={locale} />}
                actions={
                  <M3Button
                    variant={dispensed ? "tonal" : "filled"}
                    disabled={dispensed}
                    onClick={() => setDispensed(true)}
                  >
                    {dispensed ? (ar ? "تم الصرف" : "Dispensed") : ar ? "تأكيد الصرف" : "Mark Dispensed"}
                  </M3Button>
                }
              />
            </div>
          )}

          <div className="flex flex-wrap items-center justify-between gap-2 border-t border-outline-variant pt-3">
            <Link href="/login">
              <M3Button variant="text" icon="arrow_back">
                {ar ? "العودة لتسجيل الدخول" : "Back to Sign In"}
              </M3Button>
            </Link>
            <M3Badge tone="neutral">SCR-005 · Public QR</M3Badge>
          </div>
        </M3Card>
      </div>
    </main>
  );
}

export function GuestVideoJoinScreen({ token }: { token: string }) {
  const { locale, toggleLocale } = useI18n();
  const ar = locale === "ar";
  const [guestName, setGuestName] = useState("");
  const [cameraOn, setCameraOn] = useState(true);
  const [micOn, setMicOn] = useState(true);
  const [joined, setJoined] = useState(false);

  return (
    <main className="min-h-dvh bg-surface px-4 py-8 text-on-surface">
      <div className="mx-auto grid max-w-[720px] gap-4">
        <div className="flex items-center justify-between gap-3">
          <M3BrandMark
            title={ar ? "عيادات الشفاء" : "Al-Shifa Telemedicine"}
            subtitle={ar ? "انضمام ضيف للاستشارة المرئية" : "Guest Video Consultation Join"}
          />
          <M3Button variant="neutral" icon="language" onClick={toggleLocale}>
            {ar ? "English" : "العربية"}
          </M3Button>
        </div>

        {joined ? (
          <M3Card variant="outlined" className="grid gap-4 bg-inverse-surface p-6 text-inverse-on-surface">
            <div className="grid min-h-60 place-items-center gap-3 text-center">
              <M3Badge tone="primary">
                {ar ? "جلسة استشارة ضيف · مشفّرة" : "Encrypted Guest Video Stage"}
              </M3Badge>
              <span className="grid size-20 place-items-center rounded-m3-full bg-primary-container text-title-lg text-on-primary-container">
                {(guestName.trim() || "G").slice(0, 2).toUpperCase()}
              </span>
              <h2 className="text-title-lg">{guestName.trim() || (ar ? "مشارك ضيف" : "Invited Guest")}</h2>
              <p className="text-body-sm opacity-80">
                {ar
                  ? `الرمز ${token} · بانتظار موافقة الطبيب للدخول.`
                  : `Invite token ${token} · Waiting for clinician admission.`}
              </p>
            </div>
            <div className="flex flex-wrap justify-center gap-2">
              <M3Button variant="tonal" icon={micOn ? "mic" : "mic_off"} onClick={() => setMicOn((v) => !v)}>
                {micOn ? (ar ? "كتم" : "Mute") : ar ? "إلغاء الكتم" : "Unmute"}
              </M3Button>
              <M3Button variant="tonal" icon={cameraOn ? "videocam" : "videocam_off"} onClick={() => setCameraOn((v) => !v)}>
                {cameraOn ? (ar ? "إيقاف الكاميرا" : "Camera Off") : ar ? "تشغيل الكاميرا" : "Camera On"}
              </M3Button>
              <M3Button variant="destructive" icon="call_end" onClick={() => setJoined(false)}>
                {ar ? "مغادرة" : "Leave"}
              </M3Button>
            </div>
          </M3Card>
        ) : (
          <M3Card variant="outlined" className="grid gap-4 p-5">
            <div className="flex items-center justify-between gap-2">
              <h1 className="text-title-lg text-on-surface">
                {ar ? "الانضمام كضيف للاستشارة" : "Join Consultation as Invited Guest"}
              </h1>
              <M3Badge tone="primary">SCR-006</M3Badge>
            </div>
            <p className="text-body-md text-on-surface-variant">
              {ar
                ? "تم التحقق من رابط الدعوة المؤقت. أدخل اسمك واختبر الكاميرا والميكروفون قبل الانضمام."
                : "Temporary invite link verified. Enter your display name and check your camera & microphone before joining."}
            </p>
            <M3TextField
              label={ar ? "اسمك الظاهر في الجلسة" : "Your Display Name"}
              leadingIcon="person"
              placeholder={ar ? "مثال: مترجم / مرافق عائلي" : "e.g. Family Caregiver or Interpreter"}
              value={guestName}
              onChange={(e) => setGuestName(e.target.value)}
            />
            <div className="grid gap-1 rounded-m3-lg border border-outline-variant bg-surface-container-low px-4 py-2">
              <M3Switch
                label={ar ? "الكاميرا مفعّلة" : "Join with camera on"}
                checked={cameraOn}
                onChange={setCameraOn}
              />
              <M3Switch
                label={ar ? "الميكروفون مفعّل" : "Join with microphone on"}
                checked={micOn}
                onChange={setMicOn}
              />
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <Link href="/login">
                <M3Button variant="text" icon="arrow_back">
                  {ar ? "تسجيل الدخول بدلاً من ذلك" : "Sign in instead"}
                </M3Button>
              </Link>
              <M3Button
                variant="filled"
                icon="videocam"
                disabled={!guestName.trim()}
                onClick={() => setJoined(true)}
              >
                {ar ? "انضمام الآن" : "Join Video Room"}
              </M3Button>
            </div>
          </M3Card>
        )}
      </div>
    </main>
  );
}

export function NotificationsCenterScreen() {
  const { locale } = useI18n();
  const ar = locale === "ar";
  const [filter, setFilter] = useState("all");
  const [items, setItems] = useState([
    { id: "1", cat: "visit", unread: true, en: "Video visit with Dr. Omar Hassan starts in 30 minutes", ar: "تبدأ الاستشارة المرئية مع د. عمر حسن خلال ٣٠ دقيقة", time: "10m ago" },
    { id: "2", cat: "clinical", unread: true, en: "Lipid Panel lab results have been signed and released", ar: "تم اعتماد وإصدار نتائج تحليل الدهون", time: "2h ago" },
    { id: "3", cat: "billing", unread: false, en: "Receipt INV-2026-1042 (287.50 SAR incl. VAT) is ready", ar: "إيصال الفاتورة INV-2026-1042 جاهز للتحميل", time: "Yesterday" },
  ]);

  const visible = filter === "unread" ? items.filter((i) => i.unread) : items;

  return (
    <M3AppShell title={ar ? "الإشعارات" : "Notifications"} activePath="/notifications">
      <div className="grid gap-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <M3SegmentedButton
            ariaLabel={ar ? "تصفية الإشعارات" : "Filter notifications"}
            value={filter}
            onChange={(v) => setFilter(String(v))}
            segments={[
              { value: "all", label: ar ? "الكل" : "All" },
              { value: "unread", label: ar ? "غير مقروءة" : "Unread" },
            ]}
          />
          <M3Button
            variant="tonal"
            onClick={() => setItems((prev) => prev.map((i) => ({ ...i, unread: false })))}
          >
            {ar ? "تمييز الكل كمقروء" : "Mark all read"}
          </M3Button>
        </div>

        <div className="grid gap-2.5">
          {visible.map((item) => (
            <M3Row
              key={item.id}
              icon={item.cat === "billing" ? "receipt" : item.cat === "clinical" ? "science" : "notifications"}
              title={ar ? item.ar : item.en}
              detail={item.time}
              status={item.unread ? <M3Badge tone="primary">{ar ? "جديد" : "Unread"}</M3Badge> : <M3Badge tone="neutral">{ar ? "مقروء" : "Read"}</M3Badge>}
              actions={
                item.unread ? (
                  <M3Button
                    variant="text"
                    onClick={() =>
                      setItems((prev) =>
                        prev.map((n) => (n.id === item.id ? { ...n, unread: false } : n)),
                      )
                    }
                  >
                    {ar ? "تمييز كمقروء" : "Mark read"}
                  </M3Button>
                ) : undefined
              }
            />
          ))}
        </div>
      </div>
    </M3AppShell>
  );
}

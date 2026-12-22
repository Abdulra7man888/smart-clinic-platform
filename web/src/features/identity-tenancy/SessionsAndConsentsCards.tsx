"use client";

/**
 * SCR-008 sessions + consents — Sheet Active Devices & Sessions
 * (63:1746/63:2520): DELETE /users/me/sessions/${id};
 * consents: POST /consents/records/${id}/revoke.
 */
import { useState } from "react";
import {
  M3BottomSheet, M3Button, M3Card, M3Chip, M3Icon, M3SafetyBanner,
} from "@/components/m3";
import {
  apiRequest, type ConsentRecordDto, type UserSessionDto,
} from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { L, errorMessage, pickString } from "@/features/auth/auth-api";

export function SessionsCard({
  sessions, onChanged,
}: {
  sessions: UserSessionDto[];
  onChanged?: () => void;
}) {
  const { locale } = useI18n();
  const auth = useAuth();
  const [open, setOpen] = useState(false);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [revoked, setRevoked] = useState<Set<string>>(new Set());
  const visible = sessions.filter((s) => !revoked.has(s.id));

  async function revoke(id: string) {
    setBusyId(id); setError(null);
    try {
      await apiRequest(`/users/me/sessions/${id}`, {
        method: "DELETE", ctx: auth.headersCtx(),
      });
      setRevoked((prev) => new Set(prev).add(id));
      onChanged?.();
    } catch (err) {
      setError(errorMessage(err, locale));
    } finally { setBusyId(null); }
  }

  const rows = (
    <div className="flex flex-col gap-2">
      {error && <M3SafetyBanner variant="critical" title={error} />}
      {visible.length === 0 && (
        <p className="text-body-md text-on-surface-variant">
          {L(locale, "No active sessions.", "لا توجد جلسات نشطة.")}
        </p>
      )}
      {visible.map((s) => {
        const isCurrent = !!s.is_current;
        return (
          <div key={s.id}
            className="flex items-center gap-3 rounded-m3-md bg-surface-container-low p-3">
            <span className="grid size-10 shrink-0 place-items-center rounded-m3-full bg-surface-container-high text-on-surface-variant">
              <M3Icon name="person" size={22} />
            </span>
            <div className="min-w-0 flex-1">
              <p className="flex flex-wrap items-center gap-2 text-title-sm text-on-surface">
                {pickString(s, ["device_name", "device_type"],
                  L(locale, "Web Browser", "متصفح الويب"))}
                {isCurrent && (
                  <M3Chip variant="success">
                    {L(locale, "This Device", "هذا الجهاز")}
                  </M3Chip>
                )}
              </p>
              <p className="text-body-sm text-on-surface-variant">
                {[pickString(s, ["ip_address"]),
                  pickString(s, ["last_active_at", "last_seen_at", "created_at"])]
                  .filter(Boolean).join(" · ")}
              </p>
            </div>
            {!isCurrent && (
              <M3Button variant="text" loading={busyId === s.id}
                onClick={() => revoke(s.id)}>
                {L(locale, "Revoke", "إلغاء")}
              </M3Button>
            )}
          </div>
        );
      })}
    </div>
  );

  return (
    <M3Card variant="outlined" className="p-4">
      <button type="button" onClick={() => setOpen(true)}
        className="flex w-full items-center gap-3 text-start">
        <span className="grid size-10 shrink-0 place-items-center rounded-m3-full bg-primary-container text-on-primary-container">
          <M3Icon name="verified" size={22} />
        </span>
        <span className="flex-1">
          <span className="block text-title-md text-on-surface">
            {L(locale, "Active Devices", "الأجهزة النشطة")}
          </span>
          <span className="block text-body-sm text-on-surface-variant">
            {L(locale, `${visible.length} signed-in session(s)`,
              `${visible.length} جلسة مسجّلة`)}
          </span>
        </span>
        <M3Icon name="chevron_right" className="text-on-surface-variant" />
      </button>
      <M3BottomSheet
        open={open} onClose={() => setOpen(false)}
        title={L(locale, `Active Devices (${visible.length})`,
          `الأجهزة النشطة (${visible.length})`)}
      >
        <div className="flex max-h-[65dvh] flex-col gap-3 overflow-y-auto pb-2">
          <p className="text-body-md text-on-surface-variant">
            {L(locale,
              "Revoke any session you don't recognize — that device will be signed out immediately.",
              "ألغِ أي جلسة لا تعرفها — سيتم تسجيل خروج ذلك الجهاز فورًا.")}
          </p>
          {rows}
          <M3Button fullWidth onClick={() => setOpen(false)}>
            {L(locale, "Done", "تم")}
          </M3Button>
        </div>
      </M3BottomSheet>
    </M3Card>
  );
}

export function ConsentsCard({
  records, onChanged,
}: {
  records: ConsentRecordDto[];
  onChanged?: () => void;
}) {
  const { locale } = useI18n();
  const auth = useAuth();
  const [busyId, setBusyId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [revoked, setRevoked] = useState<Set<string>>(new Set());

  async function revoke(id: string) {
    setBusyId(id); setError(null);
    try {
      await apiRequest(`/consents/records/${id}/revoke`, {
        method: "POST", ctx: auth.headersCtx(), body: {},
      });
      setRevoked((prev) => new Set(prev).add(id));
      onChanged?.();
    } catch (err) {
      setError(errorMessage(err, locale));
    } finally { setBusyId(null); }
  }

  return (
    <M3Card variant="outlined" className="p-4">
      <div className="flex items-start gap-3">
        <span className="grid size-10 shrink-0 place-items-center rounded-m3-full bg-primary-container text-on-primary-container">
          <M3Icon name="shield" size={22} />
        </span>
        <div>
          <h2 className="text-title-md text-on-surface">
            {L(locale, "My Consents", "موافقاتي")}
          </h2>
          <p className="pt-1 text-body-md text-on-surface-variant">
            {L(locale, "Terms you have accepted. Revoking may limit care features.",
              "الشروط التي قبلتها. قد يحدّ الإلغاء من ميزات الرعاية.")}
          </p>
        </div>
      </div>
      {error && (
        <div className="pt-3">
          <M3SafetyBanner variant="critical" title={error} />
        </div>
      )}
      <div className="flex flex-col gap-2 pt-3">
        {records.length === 0 && (
          <p className="text-body-md text-on-surface-variant">
            {L(locale, "No consent records yet.", "لا توجد سجلات موافقة بعد.")}
          </p>
        )}
        {records.map((r) => {
          const isRevoked = revoked.has(r.id) || !!r.revoked_at;
          return (
            <div key={r.id}
              className="flex items-center gap-3 rounded-m3-md bg-surface-container-low p-3">
              <div className="min-w-0 flex-1">
                <p className="text-title-sm text-on-surface">
                  {pickString(r, ["consent_type", "template_title", "title"],
                    L(locale, "Patient Terms & Privacy",
                      "شروط المريض والخصوصية"))}
                  {r.policy_version ? ` · v${r.policy_version}` : ""}
                </p>
                <p className="text-body-sm text-on-surface-variant">
                  {pickString(r, ["signed_at", "created_at"])}
                </p>
              </div>
              {isRevoked ? (
                <M3Chip variant="neutral">{L(locale, "Revoked", "ملغاة")}</M3Chip>
              ) : (
                <>
                  <M3Chip variant="success">{L(locale, "Active", "نشطة")}</M3Chip>
                  <M3Button variant="text" loading={busyId === r.id}
                    onClick={() => revoke(r.id)}>
                    {L(locale, "Revoke", "إلغاء")}
                  </M3Button>
                </>
              )}
            </div>
          );
        })}
      </div>
    </M3Card>
  );
}

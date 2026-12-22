"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import Link from "next/link";
import {
  M3Button,
  M3Chip,
  M3Icon,
  M3StateView,
  M3StatusBadge,
  type M3IconName,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import {
  formatClinicalDate,
  type PatientTimelineItemDto,
  type PatientTimelineResponseDto,
  type TimelineItemType,
} from "@/lib/clinical-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import type { CursorPageMeta } from "@/features/identity-tenancy/types";
import { L, PatientShell } from "./patient-shared";

type TimelineFilter = "All" | TimelineItemType;

const ITEM_META: Record<
  TimelineItemType,
  {
    en: string;
    ar: string;
    icon: M3IconName;
    tone: string;
    href: string;
    actionEn: string;
    actionAr: string;
  }
> = {
  Encounter: {
    en: "Clinic Visit",
    ar: "زيارة طبية",
    icon: "stethoscope",
    tone: "bg-primary-container text-primary",
    href: "/patient/records/care-plans",
    actionEn: "View Care Plan",
    actionAr: "عرض خطة الرعاية",
  },
  Diagnosis: {
    en: "Diagnosis",
    ar: "تشخيص طبي",
    icon: "monitor_heart",
    tone: "bg-tertiary-container text-on-tertiary-container",
    href: "/patient/records/care-plans",
    actionEn: "View Care Plan",
    actionAr: "عرض خطة الرعاية",
  },
  Allergy: {
    en: "Allergy",
    ar: "حساسية موثقة",
    icon: "warning",
    tone: "bg-error-container text-on-error-container",
    href: "/patient/profile",
    actionEn: "Review Health Profile",
    actionAr: "مراجعة الملف الصحي",
  },
  Referral: {
    en: "Specialist Referral",
    ar: "إحالة تخصصية",
    icon: "assignment",
    tone: "bg-secondary-container text-on-secondary-container",
    href: "/patient/appointments",
    actionEn: "View Appointments",
    actionAr: "عرض المواعيد",
  },
  Attachment: {
    en: "Medical Document",
    ar: "مستند طبي",
    icon: "folder",
    tone: "bg-success-container text-on-success-container",
    href: "/patient/records/labs",
    actionEn: "View Reports",
    actionAr: "عرض التقارير",
  },
};

/**
 * SCR-020 — Chronological Patient Health Records Timeline (`/patient/records/timeline`).
 * Wired to live `GET /patients/{patientId}/timeline` with keyset cursor pagination.
 */
export function PatientTimelineScreen() {
  const { locale } = useI18n();
  const ar = locale === "ar";
  const { accessToken, user, activePatientProfileId, headersCtx, applyAuthResponse, isHydrating } =
    useAuth();

  const patientId = activePatientProfileId ?? user?.patient_id ?? null;

  const [filter, setFilter] = useState<TimelineFilter>("All");
  const [items, setItems] = useState<PatientTimelineItemDto[]>([]);
  const [meta, setMeta] = useState<CursorPageMeta | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadTimeline = useCallback(
    async (cursor?: string | null, append = false) => {
      if (isHydrating || !accessToken || !patientId) {
        setLoading(false);
        return;
      }
      if (append) setLoadingMore(true);
      else setLoading(true);
      setError(null);
      try {
        const params = new URLSearchParams({ limit: "20" });
        if (filter !== "All") params.set("item_type", filter);
        if (cursor) params.set("cursor", cursor);
        const res = await apiRequest<PatientTimelineResponseDto>(
          `/patients/${patientId}/timeline?${params.toString()}`,
          { ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
        );
        setItems((prev) => (append ? [...prev, ...res.data.data] : res.data.data));
        setMeta(res.data.meta);
      } catch (err) {
        setError(humanizeApiError(err, locale).detail);
      } finally {
        setLoading(false);
        setLoadingMore(false);
      }
    },
    [accessToken, filter, isHydrating, locale, patientId],
  );

  useEffect(() => {
    void loadTimeline(null, false);
  }, [loadTimeline]);

  const filterChips: Array<{ id: TimelineFilter; en: string; ar: string; icon: M3IconName }> = [
    { id: "All", en: "All Records", ar: "جميع السجلات", icon: "folder" },
    { id: "Encounter", en: "Clinic Visits", ar: "الزيارات", icon: "stethoscope" },
    { id: "Diagnosis", en: "Diagnoses", ar: "التشخيصات", icon: "monitor_heart" },
    { id: "Allergy", en: "Allergies", ar: "الحساسية", icon: "warning" },
    { id: "Referral", en: "Referrals", ar: "الإحالات", icon: "assignment" },
    { id: "Attachment", en: "Documents", ar: "المستندات", icon: "folder" },
  ];

  return (
    <PatientShell
      activePath="/patient/records/timeline"
      title={L(locale, "Health Records", "السجل الصحي")}
    >
      <div className="grid min-w-0 max-w-full gap-5">
        {/* Quick Access Record Categories */}
        <div className="grid grid-cols-1 gap-3 @min-[560px]:grid-cols-3">
          {[
            {
              href: "/patient/records/prescriptions",
              icon: "medication" as const,
              title: L(locale, "Prescriptions", "الوصفات الطبية"),
              detail: L(locale, "Medications & pharmacy codes", "الأدوية ورموز الصيدلية"),
              tone: "bg-success-container text-on-success-container",
            },
            {
              href: "/patient/records/labs",
              icon: "science" as const,
              title: L(locale, "Lab Results", "نتائج التحاليل"),
              detail: L(locale, "Diagnostic tests & healthy ranges", "نتائج المختبر والمدى الطبيعي"),
              tone: "bg-tertiary-container text-on-tertiary-container",
            },
            {
              href: "/patient/records/care-plans",
              icon: "check_circle" as const,
              title: L(locale, "Care Plan", "خطة الرعاية"),
              detail: L(locale, "Daily health goals & follow-ups", "الأهداف اليومية والمتابعة"),
              tone: "bg-primary-container text-on-primary-container",
            },
          ].map((item) => (
            <Link
              key={item.href}
              href={item.href}
              className="flex min-w-0 items-center gap-3 rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-3.5 transition-colors hover:bg-surface-container-low"
            >
              <span className={`grid size-10 shrink-0 place-items-center rounded-m3-md ${item.tone}`}>
                <M3Icon name={item.icon} size={20} />
              </span>
              <span className="min-w-0 flex-1">
                <span className="block truncate text-title-sm text-on-surface">{item.title}</span>
                <span className="block truncate text-body-sm text-on-surface-variant">{item.detail}</span>
              </span>
              <M3Icon name="chevron_right" size={18} className="shrink-0 text-on-surface-variant" />
            </Link>
          ))}
        </div>

        {/* Plain-Language Filter Chips */}
        <div
          className="flex flex-wrap items-center gap-2"
          role="group"
          aria-label={L(locale, "Filter health records", "تصفية السجلات الصحية")}
        >
          {filterChips.map((chip) => (
            <M3Chip
              key={chip.id}
              variant="filter"
              icon={chip.icon}
              selected={filter === chip.id}
              onClick={() => setFilter(chip.id)}
            >
              {ar ? chip.ar : chip.en}
            </M3Chip>
          ))}
        </div>

        {/* Visual Vertical Health Timeline */}
        {loading && items.length === 0 ? (
          <M3StateView variant="loading" title={L(locale, "Loading health timeline…", "جارٍ تحميل السجل الصحي…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadTimeline(null, false)} />
        ) : items.length === 0 ? (
          <M3StateView
            variant="empty"
            title={L(locale, "No health records yet", "لا توجد سجلات صحية بعد")}
            description={L(
              locale,
              "Your completed visits, diagnoses, documented allergies, referrals, and uploaded documents will appear here.",
              "ستظهر زياراتك المكتملة والتشخيصات والحساسية الموثقة والإحالات والمستندات المرفوعة هنا.",
            )}
          />
        ) : (
          <>
            <ol className="relative grid gap-4 before:absolute before:bottom-4 before:start-5 before:top-4 before:w-0.5 before:bg-outline-variant/80">
              {items.map((entry) => {
                const info = ITEM_META[entry.item_type];
                const rawStatus =
                  typeof entry.payload?.status === "string"
                    ? entry.payload.status
                    : typeof entry.payload?.clinical_status === "string"
                      ? entry.payload.clinical_status
                      : typeof entry.payload?.scan_status === "string"
                        ? entry.payload.scan_status
                        : "Active";

                return (
                  <li key={`${entry.item_type}-${entry.entity_id}`} className="relative flex min-w-0 items-start gap-3.5">
                    <span
                      aria-hidden="true"
                      className={`relative z-10 mt-1 grid size-10 shrink-0 place-items-center rounded-m3-full ring-4 ring-surface ${info.tone}`}
                    >
                      <M3Icon name={info.icon} size={18} />
                    </span>

                    <div className="min-w-0 flex-1 rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-4">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="text-label-md text-primary">{ar ? info.ar : info.en}</span>
                          <span className="text-label-sm text-on-surface-variant">
                            · {formatClinicalDate(entry.occurred_at, locale)}
                          </span>
                        </div>
                        <M3StatusBadge status={rawStatus} locale={locale} />
                      </div>

                      <p className="mt-2 break-words text-body-md text-on-surface">{entry.summary}</p>

                      <div className="mt-3 flex justify-end border-t border-outline-variant/60 pt-3">
                        <Link href={info.href}>
                          <M3Button variant="tonal" trailingIcon="chevron_right">
                            {ar ? info.actionAr : info.actionEn}
                          </M3Button>
                        </Link>
                      </div>
                    </div>
                  </li>
                );
              })}
            </ol>

            {meta?.has_more && meta.next_cursor && (
              <div className="flex justify-center">
                <M3Button
                  variant="outlined"
                  disabled={loadingMore}
                  onClick={() => void loadTimeline(meta.next_cursor, true)}
                >
                  {loadingMore
                    ? L(locale, "Loading…", "جارٍ التحميل…")
                    : L(locale, "Load Older Records", "تحميل سجلات أقدم")}
                </M3Button>
              </div>
            )}
          </>
        )}
      </div>
    </PatientShell>
  );
}

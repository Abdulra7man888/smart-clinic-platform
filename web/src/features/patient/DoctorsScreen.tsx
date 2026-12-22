"use client";
/**
 * SCR-011 Find Care / Doctor Discovery — 1:1 Figma 67:2369 Desktop / 66:2485 Mobile.
 * Left card: Available Doctors list + Book Visit / Filter: Video actions.
 * Right card (300px): Filters (Visit Type, Branch, Department).
 */
import { useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import {
  M3Button, M3Chip, M3Icon, M3SearchBar, M3Select, M3StateView,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { errorMessage } from "@/features/auth/auth-api";
import type { BranchDto, DepartmentDto } from "@/features/identity-tenancy/types";
import {
  formatLocalDateTime, type CursorPageMetaDto, type DoctorDiscoveryCardDto,
} from "@/features/scheduling/types";
import { L, money, pickNum, pickStr } from "./patient-shared";

export const VISIT_FILTERS = ["Video", "InPerson", "AudioOnly"] as const;

export function doctorName(d: DoctorDiscoveryCardDto, locale: string): string {
  return (locale === "ar" ? d.full_name_ar : undefined)
    ?? pickStr(d, ["full_name", "name", "doctor_name"]) ?? "—";
}

export function DoctorsScreen({ initialDoctors }: {
  initialDoctors?: DoctorDiscoveryCardDto[];
}) {
  const auth = useAuth();
  const { locale } = useI18n();
  const router = useRouter();
  const [q, setQ] = useState("");
  const [debouncedQ, setDebouncedQ] = useState("");
  const [branchId, setBranchId] = useState("");
  const [departmentId, setDepartmentId] = useState("");
  const [visitType, setVisitType] = useState("");
  const [branches, setBranches] = useState<BranchDto[]>([]);
  const [departments, setDepartments] = useState<DepartmentDto[]>([]);
  const [doctors, setDoctors] = useState<DoctorDiscoveryCardDto[]>(initialDoctors ?? []);
  const [selectedId, setSelectedId] = useState<string | null>(initialDoctors?.[0]?.id ?? null);
  const [cursor, setCursor] = useState<string | null>(null);
  const [loading, setLoading] = useState(!initialDoctors);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const t = setTimeout(() => setDebouncedQ(q.trim()), 350);
    return () => clearTimeout(t);
  }, [q]);

  useEffect(() => {
    void (async () => {
      try {
        const [b, d] = await Promise.all([
          apiRequest<{ data: BranchDto[] }>("/discovery/branches", { ctx: auth.headersCtx() }),
          apiRequest<{ data: DepartmentDto[] }>("/discovery/departments", { ctx: auth.headersCtx() }),
        ]);
        setBranches(b.data.data ?? []);
        setDepartments(d.data.data ?? []);
      } catch { /* filters optional */ }
    })();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function load(nextCursor?: string) {
    setLoading(true);
    setError(null);
    const params = new URLSearchParams({ limit: "20" });
    if (debouncedQ) params.set("q", debouncedQ);
    if (branchId) params.set("branch_id", branchId);
    if (departmentId) params.set("department_id", departmentId);
    if (visitType) params.set("visit_type", visitType);
    if (nextCursor) params.set("cursor", nextCursor);
    try {
      const { data } = await apiRequest<{
        data: DoctorDiscoveryCardDto[];
        meta: CursorPageMetaDto;
      }>(`/discovery/doctors?${params.toString()}`, { ctx: auth.headersCtx() });
      const list = data.data ?? [];
      setDoctors((prev) => (nextCursor ? [...prev, ...list] : list));
      if (!nextCursor && list[0]) setSelectedId(list[0].id);
      setCursor(data.meta?.next_cursor ?? null);
    } catch (e) {
      setError(errorMessage(e, locale));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    if (!initialDoctors || debouncedQ || branchId || departmentId || visitType) {
      void load();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [debouncedQ, branchId, departmentId, visitType]);

  const activeDocId = selectedId ?? doctors[0]?.id ?? null;

  return (
    <div className="grid gap-5 @min-[900px]:grid-cols-[1fr_300px]">
      {/* Left Main Card: Available Doctors (Figma 67:2369) */}
      <section className="min-w-0 rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-4 @min-[640px]:p-6">
        <div className="flex items-center justify-between gap-3">
          <h2 className="text-title-md text-on-surface">
            {L(locale, "Available Doctors", "الأطباء المتاحون")}
          </h2>
          <span className="rounded-m3-full bg-primary-container px-3 py-1 text-label-sm text-on-primary-container">
            {`${doctors.length} ${L(locale, "Doctors", "طبيب")}`}
          </span>
        </div>

        <div className="mt-4">
          <M3SearchBar
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder={L(locale, "Search doctors or specialties…", "ابحث عن أطباء أو تخصصات…")}
            aria-label={L(locale, "Search doctors", "ابحث عن أطباء")}
          />
        </div>

        <div className="mt-4">
          {loading && doctors.length === 0 ? (
            <M3StateView variant="loading" title={L(locale, "Finding doctors…", "جارٍ البحث عن الأطباء…")} />
          ) : error ? (
            <M3StateView
              variant="error"
              title={error}
              actionLabel={L(locale, "Retry", "إعادة المحاولة")}
              onAction={() => void load()}
            />
          ) : doctors.length === 0 ? (
            <M3StateView
              variant="empty"
              title={L(locale, "No doctors match your filters", "لا أطباء يطابقون عوامل التصفية")}
            />
          ) : (
            <div className="flex flex-col gap-3">
              {doctors.map((doc) => {
                const fee = doc.starting_fee ?? pickNum(doc, ["consultation_fee", "fee", "price"]);
                const rating = doc.average_rating ?? pickNum(doc, ["rating_average", "rating"]);
                const dept = doc.departments?.[0];
                const branch = doc.branches?.[0];
                const specialtyLabel =
                  (locale === "ar" ? dept?.name_ar : undefined) ??
                  dept?.name ??
                  pickStr(doc, [locale === "ar" ? "specialty_ar" : "specialty", "specialty"]);
                const branchLabel =
                  (locale === "ar" ? branch?.name_ar : undefined) ??
                  branch?.name ??
                  pickStr(doc, ["branch_name"]);
                const nextAt = pickStr(doc, ["next_available_at"]);
                const selected = activeDocId === doc.id;
                return (
                  <button
                    key={doc.id}
                    type="button"
                    onClick={() => {
                      setSelectedId(doc.id);
                      router.push(`/patient/doctors/${doc.id}`);
                    }}
                    className={`flex w-full items-center justify-between gap-4 rounded-m3-md border px-4 py-3.5 text-start transition-colors ${
                      selected
                        ? "border-primary bg-surface-container-low"
                        : "border-outline-variant bg-surface-container-low hover:border-outline"
                    }`}
                  >
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-title-sm text-on-surface">
                        {[doctorName(doc, locale), specialtyLabel].filter(Boolean).join(" · ")}
                      </p>
                      <p className="mt-0.5 flex flex-wrap items-center gap-1.5 text-body-sm text-on-surface-variant">
                        {branchLabel && <span>{branchLabel}</span>}
                        {branchLabel && rating !== undefined && <span>·</span>}
                        {rating !== undefined && (
                          <span className="inline-flex items-center gap-0.5">
                            <M3Icon name="star" size={14} filled className="text-warning" />
                            <span>
                              {rating.toFixed(1)}
                              {doc.review_count ? ` (${doc.review_count})` : ""}
                            </span>
                          </span>
                        )}
                        {fee !== undefined && (
                          <>
                            <span>·</span>
                            <span>{money(fee, locale, doc.currency)}</span>
                          </>
                        )}
                      </p>
                    </div>
                    <span className="shrink-0 rounded-m3-full bg-primary-container px-3 py-1 text-label-sm text-on-primary-container">
                      {nextAt ? formatLocalDateTime(nextAt) : L(locale, "View Slots", "عرض المواعيد")}
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        <div className="mt-5 flex flex-wrap items-center gap-3">
          <M3Button
            disabled={!activeDocId}
            onClick={() => activeDocId && router.push(`/patient/doctors/${activeDocId}`)}
          >
            {L(locale, "Book Visit", "احجز زيارة")}
          </M3Button>
          <M3Button
            variant="tonal"
            onClick={() => setVisitType((v) => (v === "Video" ? "" : "Video"))}
          >
            {visitType === "Video"
              ? L(locale, "Filter: Video ✓", "تصفية: مرئي ✓")
              : L(locale, "Filter: Video", "تصفية: مرئي")}
          </M3Button>
          {cursor && (
            <M3Button variant="outlined" loading={loading} onClick={() => void load(cursor)}>
              {L(locale, "Load more", "تحميل المزيد")}
            </M3Button>
          )}
        </div>
      </section>

      {/* Right Filters Card (300px — Figma 67:2369) */}
      <aside className="h-fit rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-5">
        <h2 className="text-title-md text-on-surface">{L(locale, "Filters", "التصفية")}</h2>
        <div className="mt-4 flex flex-col gap-4">
          <div>
            <p className="mb-2 text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">
              {L(locale, "Visit Type", "نوع الزيارة")}
            </p>
            <div className="flex flex-wrap gap-2">
              {VISIT_FILTERS.map((v) => (
                <M3Chip
                  key={v}
                  variant="filter"
                  selected={visitType === v}
                  onClick={() => setVisitType(visitType === v ? "" : v)}
                >
                  {v === "InPerson"
                    ? L(locale, "In-Clinic", "حضوري")
                    : v === "AudioOnly"
                      ? L(locale, "Audio", "صوتي")
                      : L(locale, "Video", "مرئي")}
                </M3Chip>
              ))}
            </div>
          </div>

          <M3Select
            label={L(locale, "Branch", "الفرع")}
            value={branchId}
            onChange={(e) => setBranchId(e.target.value)}
          >
            <option value="">{L(locale, "All branches", "كل الفروع")}</option>
            {branches.map((b) => (
              <option key={b.id} value={b.id}>
                {(locale === "ar" ? b.name_ar : undefined) ?? b.name ?? b.id}
              </option>
            ))}
          </M3Select>

          <M3Select
            label={L(locale, "Department", "القسم")}
            value={departmentId}
            onChange={(e) => setDepartmentId(e.target.value)}
          >
            <option value="">{L(locale, "All departments", "كل الأقسام")}</option>
            {departments.map((d) => (
              <option key={d.id} value={d.id}>
                {(locale === "ar" ? d.name_ar : undefined) ?? d.name ?? d.id}
              </option>
            ))}
          </M3Select>
        </div>
      </aside>
    </div>
  );
}

export default DoctorsScreen;

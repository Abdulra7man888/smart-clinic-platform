"use client";

import React, { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { useParams, useRouter } from "next/navigation";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge } from "@/ui/primitives";
import {
  formatLocalDateTime,
  SlotPicker,
  WaitlistSheet,
  type AvailableSlotDto,
  type CursorPageMetaDto,
  type DoctorDetailDiscoveryDto,
  type ReviewDto,
  type VisitType,
} from "@/features/scheduling";

export default function DoctorProfileAndSlotsPage() {
  const params = useParams<{ doctorId: string }>();
  const router = useRouter();
  const doctorId = params?.doctorId ?? "";
  const { headersCtx, applyAuthResponse } = useAuth();
  const { t } = useI18n();

  const [doctor, setDoctor] = useState<DoctorDetailDiscoveryDto | null>(null);
  const [reviews, setReviews] = useState<ReviewDto[]>([]);
  const [selectedBranchId, setSelectedBranchId] = useState("");
  const [visitType, setVisitType] = useState<VisitType>("Video");
  const [selectedSlot, setSelectedSlot] = useState<AvailableSlotDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const loadDoctor = useCallback(async () => {
    if (!doctorId) return;
    setLoading(true);
    setError(null);
    try {
      const ctx = headersCtx();
      const [docRes, revRes] = await Promise.all([
        apiRequest<DoctorDetailDiscoveryDto>(`/discovery/doctors/${doctorId}`, {
          ctx,
          onTokenRefreshed: applyAuthResponse,
        }),
        apiRequest<{ data: ReviewDto[]; meta: CursorPageMetaDto }>(
          `/discovery/doctors/${doctorId}/reviews?limit=10`,
          { ctx, onTokenRefreshed: applyAuthResponse },
        ),
      ]);
      setDoctor(docRes.data);
      setReviews(revRes.data.data);
      if (docRes.data.branches.length > 0) {
        setSelectedBranchId((prev) => prev || docRes.data.branches[0].id);
      }
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load doctor profile");
    } finally {
      setLoading(false);
    }
  }, [applyAuthResponse, doctorId, headersCtx]);

  useEffect(() => {
    void loadDoctor();
  }, [loadDoctor]);

  const activeBranch = doctor?.branches.find((b) => b.id === selectedBranchId) ?? doctor?.branches[0];

  const handleProceedToCheckout = () => {
    if (!doctor || !activeBranch || !selectedSlot) return;
    const qs = new URLSearchParams({
      clinicId: activeBranch.clinic_id,
      branchId: activeBranch.id,
      doctorId: doctor.id,
      doctorName: doctor.full_name,
      branchName: activeBranch.name,
      visitType,
      startAt: selectedSlot.start_at,
      endAt: selectedSlot.end_at,
    });
    if (doctor.departments[0]?.id) {
      qs.set("departmentId", doctor.departments[0].id);
    }
    router.push(`/patient/checkout?${qs.toString()}`);
  };

  return (
    <AppShell title={t("scr.012.title")} screenId="SCR-012">
      <div style={{ display: "grid", gap: "1.25rem" }}>
        <div>
          <Link href="/patient/doctors">
            <Button variant="outlined">← Back to Doctor Discovery</Button>
          </Link>
        </div>

        {error && <Banner tone="critical">{error}</Banner>}
        {loading && <StateView state="loading" title="Loading clinician profile & availability..." />}

        {!loading && doctor && (
          <>
            <Card
              title={`Dr. ${doctor.full_name}${doctor.full_name_ar ? ` — ${doctor.full_name_ar}` : ""}`}
              subtitle={`${doctor.license_issuing_authority} License ${doctor.license_number} · ${doctor.years_of_experience} yrs experience`}
            >
              <div style={{ display: "grid", gap: "0.75rem" }}>
                <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap" }}>
                  <StatusBadge label={`★ ${doctor.average_rating.toFixed(1)} (${doctor.review_count} reviews)`} tone="success" />
                  {doctor.is_available_now && <StatusBadge label="Available Now" tone="success" />}
                  {doctor.departments.map((d) => (
                    <StatusBadge key={d.id} label={d.name} />
                  ))}
                  {doctor.languages.map((lang) => (
                    <StatusBadge key={lang} label={lang.toUpperCase()} />
                  ))}
                </div>
                {doctor.bio && <p style={{ margin: 0, lineHeight: 1.55 }}>{doctor.bio}</p>}
                {doctor.bio_ar && (
                  <p style={{ margin: 0, color: "var(--m3-on-surface-variant)", direction: "rtl" }}>
                    {doctor.bio_ar}
                  </p>
                )}
              </div>
            </Card>

            <Card title="Select Branch, Modality & Time Slot" subtitle="All times are computed in real time from active schedules and displayed in your local timezone.">
              <div style={{ display: "grid", gap: "1rem" }}>
                <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(200px, 1fr))", gap: "0.75rem" }}>
                  <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
                    <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Clinic Branch</span>
                    <select
                      className="m3-input"
                      value={activeBranch?.id ?? ""}
                      onChange={(e) => {
                        setSelectedBranchId(e.target.value);
                        setSelectedSlot(null);
                      }}
                    >
                      {doctor.branches.map((b) => (
                        <option key={b.id} value={b.id}>
                          {b.name} ({b.branch_type})
                        </option>
                      ))}
                    </select>
                  </label>

                  <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
                    <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Visit Type</span>
                    <select
                      className="m3-input"
                      value={visitType}
                      onChange={(e) => {
                        setVisitType(e.target.value as VisitType);
                        setSelectedSlot(null);
                      }}
                    >
                      <option value="Video">Video Telemedicine</option>
                      <option value="AudioOnly">Audio Only</option>
                      <option value="InPerson">In-Person Visit</option>
                    </select>
                  </label>
                </div>

                {activeBranch ? (
                  <SlotPicker
                    doctorId={doctor.id}
                    branchId={activeBranch.id}
                    visitType={visitType}
                    selectedStartAt={selectedSlot?.start_at ?? null}
                    onSelect={setSelectedSlot}
                  />
                ) : (
                  <Banner tone="warning">This doctor is not currently assigned to an active branch.</Banner>
                )}

                {selectedSlot && (
                  <div
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                      flexWrap: "wrap",
                      gap: "0.75rem",
                      padding: "0.85rem 1rem",
                      borderRadius: "var(--m3-radius-md)",
                      background: "var(--m3-primary-container)",
                      color: "var(--m3-on-primary-container)",
                    }}
                  >
                    <div>
                      <strong>Selected Slot:</strong> {formatLocalDateTime(selectedSlot.start_at)} ({visitType})
                    </div>
                    <Button onClick={handleProceedToCheckout}>Continue to Checkout →</Button>
                  </div>
                )}
              </div>
            </Card>

            {activeBranch && (
              <Card
                title="Need an Earlier Slot? Join the Waitlist"
                subtitle="Automatically receive a 30-minute priority offer when another patient cancels or reschedules."
              >
                <WaitlistSheet
                  clinicId={activeBranch.clinic_id}
                  branchId={activeBranch.id}
                  doctorId={doctor.id}
                  defaultVisitType={visitType}
                />
              </Card>
            )}

            <Card title={`Verified Patient Reviews (${reviews.length})`}>
              {reviews.length === 0 ? (
                <p style={{ margin: 0, color: "var(--m3-on-surface-variant)" }}>
                  No published reviews yet.
                </p>
              ) : (
                <div style={{ display: "grid", gap: "0.75rem" }}>
                  {reviews.map((rev) => (
                    <div
                      key={rev.id}
                      style={{
                        paddingBottom: "0.75rem",
                        borderBottom: "1px solid var(--m3-outline-variant)",
                      }}
                    >
                      <div style={{ display: "flex", justifyContent: "space-between", gap: "0.5rem" }}>
                        <strong>{rev.is_anonymous ? "Anonymous Patient" : rev.patient_display_name ?? "Verified Patient"}</strong>
                        <StatusBadge label={`★ ${rev.rating}/5`} tone="success" />
                      </div>
                      {rev.comment && <p style={{ margin: "0.35rem 0 0" }}>{rev.comment}</p>}
                    </div>
                  ))}
                </div>
              )}
            </Card>
          </>
        )}
      </div>
    </AppShell>
  );
}

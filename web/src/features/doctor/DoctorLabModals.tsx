"use client";

import React from "react";
import {
  M3BottomSheet,
  M3Button,
  M3Dialog,
  M3Select,
  M3TextField,
} from "@/components/m3";
import type { EncounterDetailDto } from "@/lib/clinical-api";
import type {
  LabAbnormalFlag,
  LabOrderCategory,
  LabOrderDto,
  LabOrderPriority,
} from "@/lib/labs-api";
import type { PatientSummaryDto } from "@/features/identity-tenancy/types";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

export interface DoctorLabModalsProps {
  locale: "en" | "ar";
  busy: boolean;
  patients: PatientSummaryDto[];
  encounters: EncounterDetailDto[];
  orderOpen: boolean;
  onCloseOrder: () => void;
  orderPatientId: string;
  setOrderPatientId: (v: string) => void;
  orderEncounterId: string;
  setOrderEncounterId: (v: string) => void;
  orderCategory: LabOrderCategory;
  setOrderCategory: (v: LabOrderCategory) => void;
  testCode: string;
  setTestCode: (v: string) => void;
  testName: string;
  setTestName: (v: string) => void;
  priority: LabOrderPriority;
  setPriority: (v: LabOrderPriority) => void;
  fastingRequired: boolean;
  setFastingRequired: (v: boolean) => void;
  indication: string;
  setIndication: (v: string) => void;
  onCreateOrder: () => void;
  ingestTarget: LabOrderDto | null;
  onCloseIngest: () => void;
  biomarkerName: string;
  setBiomarkerName: (v: string) => void;
  biomarkerValue: string;
  setBiomarkerValue: (v: string) => void;
  biomarkerUnit: string;
  setBiomarkerUnit: (v: string) => void;
  refLow: string;
  setRefLow: (v: string) => void;
  refHigh: string;
  setRefHigh: (v: string) => void;
  abnormalFlag: LabAbnormalFlag;
  setAbnormalFlag: (v: LabAbnormalFlag) => void;
  onIngestResult: () => void;
  reviewTarget: LabOrderDto | null;
  onCloseReview: () => void;
  reviewComment: string;
  setReviewComment: (v: string) => void;
  onReviewOrder: () => void;
  cancelTarget: LabOrderDto | null;
  onCloseCancel: () => void;
  cancelReason: string;
  setCancelReason: (v: string) => void;
  onCancelOrder: () => void;
}

export function DoctorLabModals(props: DoctorLabModalsProps) {
  const { locale, busy } = props;

  return (
    <>
      <M3BottomSheet
        open={props.orderOpen}
        onClose={props.onCloseOrder}
        title={L(locale, "Order New Lab Test", "طلب تحليل مخبري جديد")}
      >
        <div className="grid gap-3">
          <M3Select
            label={L(locale, "Patient", "المريض")}
            value={props.orderPatientId}
            onChange={(e) => props.setOrderPatientId(e.target.value)}
          >
            {props.patients.map((p) => (
              <option key={p.id} value={p.id}>
                {p.first_name} {p.last_name}
              </option>
            ))}
          </M3Select>
          <M3Select
            label={L(locale, "Visit / Encounter", "الزيارة الطبية")}
            value={props.orderEncounterId}
            onChange={(e) => props.setOrderEncounterId(e.target.value)}
          >
            {props.encounters.length === 0 ? (
              <option value="">{L(locale, "No recent visits available", "لا توجد زيارات حديثة")}</option>
            ) : (
              props.encounters.map((enc) => (
                <option key={enc.id} value={enc.id}>
                  {enc.encounter_number} · {enc.encounter_type} ({enc.status})
                </option>
              ))
            )}
          </M3Select>
          <div className="grid gap-3 @min-[480px]:grid-cols-2">
            <M3Select
              label={L(locale, "Category", "التصنيف")}
              value={props.orderCategory}
              onChange={(e) => props.setOrderCategory(e.target.value as LabOrderCategory)}
            >
              <option value="Laboratory">{L(locale, "Laboratory", "مخبري")}</option>
              <option value="Imaging">{L(locale, "Imaging", "أشعة وتصوير")}</option>
              <option value="Pathology">{L(locale, "Pathology", "أنسجة")}</option>
            </M3Select>
            <M3Select
              label={L(locale, "Priority", "الأولوية")}
              value={props.priority}
              onChange={(e) => props.setPriority(e.target.value as LabOrderPriority)}
            >
              <option value="Routine">{L(locale, "Routine", "اعتيادي")}</option>
              <option value="Urgent">{L(locale, "Urgent", "عاجل")}</option>
              <option value="Emergency">{L(locale, "Emergency", "طارئ")}</option>
            </M3Select>
          </div>
          <div className="grid gap-3 @min-[480px]:grid-cols-2">
            <M3TextField
              label={L(locale, "Test Code", "رمز التحليل")}
              value={props.testCode}
              onChange={(e) => props.setTestCode(e.target.value)}
            />
            <M3TextField
              label={L(locale, "Test / Panel Name", "اسم التحليل")}
              value={props.testName}
              onChange={(e) => props.setTestName(e.target.value)}
            />
          </div>
          <M3TextField
            label={L(locale, "Clinical Indication", "المبرر الطبي")}
            value={props.indication}
            onChange={(e) => props.setIndication(e.target.value)}
            placeholder={L(locale, "e.g. Annual fasting check", "مثال: فحص دوري صائم")}
          />
          <label className="flex items-center gap-2 text-body-md text-on-surface">
            <input
              type="checkbox"
              checked={props.fastingRequired}
              onChange={(e) => props.setFastingRequired(e.target.checked)}
            />
            {L(locale, "Fasting required before sample collection", "يتطلب صياماً قبل سحب العينة")}
          </label>
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={props.onCloseOrder}>
              {L(locale, "Cancel", "إلغاء")}
            </M3Button>
            <M3Button
              variant="filled"
              fullWidth
              disabled={busy || !props.orderEncounterId || !props.testCode.trim() || !props.testName.trim()}
              onClick={props.onCreateOrder}
            >
              {L(locale, "Submit Order", "إرسال الطلب")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3BottomSheet
        open={props.ingestTarget !== null}
        onClose={props.onCloseIngest}
        title={L(locale, "Record Biomarker Result", "إدخال نتيجة التحليل")}
      >
        <div className="grid gap-3">
          <M3TextField
            label={L(locale, "Biomarker Name", "اسم المؤشر")}
            value={props.biomarkerName}
            onChange={(e) => props.setBiomarkerName(e.target.value)}
          />
          <div className="grid gap-3 @min-[480px]:grid-cols-2">
            <M3TextField
              label={L(locale, "Measured Value", "القيمة")}
              value={props.biomarkerValue}
              onChange={(e) => props.setBiomarkerValue(e.target.value)}
            />
            <M3TextField
              label={L(locale, "Unit", "الوحدة")}
              value={props.biomarkerUnit}
              onChange={(e) => props.setBiomarkerUnit(e.target.value)}
            />
          </div>
          <div className="grid gap-3 @min-[480px]:grid-cols-2">
            <M3TextField
              label={L(locale, "Healthy Low", "الحد الأدنى الطبيعي")}
              value={props.refLow}
              onChange={(e) => props.setRefLow(e.target.value)}
            />
            <M3TextField
              label={L(locale, "Healthy High", "الحد الأعلى الطبيعي")}
              value={props.refHigh}
              onChange={(e) => props.setRefHigh(e.target.value)}
            />
          </div>
          <M3Select
            label={L(locale, "Flag", "التصنيف")}
            value={props.abnormalFlag}
            onChange={(e) => props.setAbnormalFlag(e.target.value as LabAbnormalFlag)}
          >
            <option value="Normal">{L(locale, "Normal", "طبيعي")}</option>
            <option value="Low">{L(locale, "Low", "منخفض")}</option>
            <option value="High">{L(locale, "High", "مرتفع")}</option>
            <option value="CriticalLow">{L(locale, "Critical Low", "منخفض بشدة")}</option>
            <option value="CriticalHigh">{L(locale, "Critical High", "مرتفع بشدة")}</option>
            <option value="Abnormal">{L(locale, "Abnormal", "غير طبيعي")}</option>
          </M3Select>
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={props.onCloseIngest}>
              {L(locale, "Cancel", "إلغاء")}
            </M3Button>
            <M3Button
              variant="filled"
              fullWidth
              disabled={busy || !props.biomarkerName.trim() || !props.biomarkerValue.trim()}
              onClick={props.onIngestResult}
            >
              {L(locale, "Save Result", "حفظ النتيجة")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3BottomSheet
        open={props.reviewTarget !== null}
        onClose={props.onCloseReview}
        title={L(locale, "Sign Off & Release Results", "اعتماد وإصدار النتائج")}
      >
        <div className="grid gap-3">
          <M3TextField
            label={L(locale, "Patient-Friendly Note (Optional)", "ملاحظة واضحة للمريض (اختياري)")}
            value={props.reviewComment}
            onChange={(e) => props.setReviewComment(e.target.value)}
            placeholder={L(locale, "e.g. Results look great, continue current plan", "مثال: النتائج جيدة، استمر على الخطة الحالية")}
          />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={props.onCloseReview}>
              {L(locale, "Cancel", "إلغاء")}
            </M3Button>
            <M3Button variant="filled" fullWidth disabled={busy} onClick={props.onReviewOrder}>
              {L(locale, "Confirm Release", "تأكيد الإصدار")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3Dialog
        open={props.cancelTarget !== null}
        onClose={props.onCloseCancel}
        icon="warning"
        destructive
        title={L(locale, "Cancel Lab Order?", "إلغاء طلب التحليل؟")}
        confirmLabel={L(locale, "Confirm Cancellation", "تأكيد الإلغاء")}
        cancelLabel={L(locale, "Keep Order", "تراجع")}
        onConfirm={props.onCancelOrder}
      >
        <div className="grid gap-3">
          <p>
            {L(
              locale,
              "Provide a brief reason (min. 3 characters) before cancelling this diagnostic order.",
              "أدخل سبباً مختصراً (٣ أحرف على الأقل) قبل إلغاء طلب التحليل.",
            )}
          </p>
          <M3TextField
            label={L(locale, "Cancellation Reason", "سبب الإلغاء")}
            value={props.cancelReason}
            onChange={(e) => props.setCancelReason(e.target.value)}
            placeholder={L(locale, "e.g. Duplicate order placed", "مثال: طلب مكرر")}
          />
        </div>
      </M3Dialog>
    </>
  );
}

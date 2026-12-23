"use client";

import React, { useState } from "react";
import {
  M3BottomSheet,
  M3Button,
  M3Card,
  M3ResponsiveTable,
  M3Row,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

export { BillingInvoicesScreen } from "./BillingInvoicesScreen";
export {
  BillingPricingScreen,
  BillingRefundsScreen,
  BillingReportsScreen,
} from "./BillingOperationsScreens";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

interface ClaimItem {
  id: string;
  insurer: string;
  patient: string;
  amount: string;
  status: "Pending" | "Paid" | "Failed";
  note?: string;
}

export function BillingEligibilityScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [policyNo, setPolicyNo] = useState("BP-884102");
  const [checked, setChecked] = useState(true);

  return (
    <M3AppShell title={L(locale, "Insurance Eligibility", "أهلية التأمين")} activePath="/billing/eligibility">
      <div className="grid gap-4 @min-[760px]:grid-cols-2">
        <M3Card variant="outlined" title={L(locale, "Check Member Policy", "فحص وثيقة المستفيد")}>
          <div className="grid gap-3">
            <M3TextField
              label={L(locale, "Policy / National ID Number", "رقم الوثيقة / الهوية")}
              value={policyNo}
              onChange={(e) => setPolicyNo(e.target.value)}
              errorText={!policyNo.trim() ? L(locale, "Enter a policy or ID number", "أدخل رقم الوثيقة أو الهوية") : undefined}
            />
            <M3Button
              variant="filled"
              icon="verified_user"
              disabled={!policyNo.trim()}
              onClick={() => {
                setChecked(true);
                showToast(L(locale, `Verified eligibility for ${policyNo}`, `تم التحقق من الأهلية للوثيقة ${policyNo}`));
              }}
            >
              {L(locale, "Run Eligibility Check", "التحقق من الأهلية")}
            </M3Button>
          </div>
        </M3Card>

        {checked && (
          <M3Card variant="outlined" title={L(locale, "Eligibility Result", "نتيجة الأهلية")} aside={<M3StatusBadge status="Active" locale={locale} />}>
            <div className="grid gap-2.5">
              <M3Row icon="verified_user" title="Bupa Arabia · Gold Network" detail={`Policy ${policyNo} · Co-pay 20% (Cap 100 SAR)`} />
              <M3Row icon="check_circle" title={L(locale, "Telemedicine Covered", "تغطية الاستشارات عن بُعد")} detail={L(locale, "No pre-approval required for routine consults", "لا يتطلب موافقة مسبقة للزيارات الاعتيادية")} />
            </div>
          </M3Card>
        )}
      </div>
    </M3AppShell>
  );
}

export function BillingClaimsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [claims, setClaims] = useState<ClaimItem[]>([
    { id: "CLM-4410", insurer: "Bupa Arabia", patient: "Sara Al-Mansour", amount: "230.00 SAR", status: "Pending" },
    { id: "CLM-4412", insurer: "MedGulf", patient: "Nadia Al-Mutairi", amount: "310.00 SAR", status: "Failed", note: "Missing diagnosis attachment" },
    { id: "CLM-4411", insurer: "Tawuniya", patient: "Faisal Al-Qahtani", amount: "410.00 SAR", status: "Paid" },
  ]);
  const [appealTarget, setAppealTarget] = useState<ClaimItem | null>(null);
  const [appealNote, setAppealNote] = useState("");

  return (
    <M3AppShell title={L(locale, "Claims Queue", "قائمة المطالبات")} activePath="/billing/claims">
      <M3ResponsiveTable
        ariaLabel={L(locale, "Claims queue", "قائمة المطالبات")}
        columns={[L(locale, "Claim ID", "رقم المطالبة"), L(locale, "Insurer & Patient", "التأمين والمريض"), L(locale, "Amount", "المبلغ"), L(locale, "Status", "الحالة"), L(locale, "Action", "إجراء")]}
        rows={claims.map((c) => ({
          id: c.id,
          cells: [
            c.id,
            `${c.insurer} · ${c.patient}${c.note ? ` (${c.note})` : ""}`,
            c.amount,
            <M3StatusBadge key={`st-${c.id}`} status={c.status} locale={locale} />,
            c.status === "Pending" ? (
              <M3Button
                key={`sb-${c.id}`}
                variant="text"
                onClick={() => {
                  setClaims((prev) => prev.map((x) => (x.id === c.id ? { ...x, status: "Paid" } : x)));
                  showToast(L(locale, `Submitted claim ${c.id}`, `تم إرسال المطالبة ${c.id}`));
                }}
              >
                {L(locale, "Submit Batch", "إرسال")}
              </M3Button>
            ) : c.status === "Failed" ? (
              <M3Button
                key={`ap-${c.id}`}
                variant="tonal"
                onClick={() => {
                  setAppealTarget(c);
                  setAppealNote("Attached signed clinical note and ICD-10 justification");
                }}
              >
                {L(locale, "Appeal", "اعتراض وإعادة إرسال")}
              </M3Button>
            ) : (
              "—"
            ),
          ],
        }))}
      />

      <M3BottomSheet
        open={appealTarget !== null}
        onClose={() => setAppealTarget(null)}
        title={L(locale, `Appeal Rejected Claim ${appealTarget?.id ?? ""}`, `إعادة تقديم المطالبة ${appealTarget?.id ?? ""}`)}
      >
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Supporting Note / Correction", "ملاحظة التصحيح والمرفقات")} value={appealNote} onChange={(e) => setAppealNote(e.target.value)} />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setAppealTarget(null)}>{L(locale, "Cancel", "إلغاء")}</M3Button>
            <M3Button
              variant="filled"
              fullWidth
              disabled={!appealNote.trim()}
              onClick={() => {
                if (!appealTarget) return;
                const id = appealTarget.id;
                setClaims((prev) =>
                  prev.map((x) => (x.id === id ? { ...x, status: "Pending", note: appealNote.trim() } : x)),
                );
                setAppealTarget(null);
                showToast(L(locale, `Claim ${id} resubmitted for review`, `تمت إعادة إرسال المطالبة ${id} للمراجعة`));
              }}
            >
              {L(locale, "Resubmit Claim", "إعادة إرسال")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>
    </M3AppShell>
  );
}

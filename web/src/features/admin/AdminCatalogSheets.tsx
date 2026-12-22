"use client";

import React from "react";
import { M3BottomSheet, M3Button, M3Dialog, M3Select, M3TextField } from "@/components/m3";
import type {
  ClinicalNoteTemplateDto,
  FormularyDrugDto,
  TriageQuestionnaireDto,
} from "@/lib/clinical-api";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

export interface AdminCatalogSheetsProps {
  locale: "en" | "ar";
  saving: boolean;
  // Drug sheet
  drugSheetOpen: boolean;
  setDrugSheetOpen: (open: boolean) => void;
  editingDrug: FormularyDrugDto | null;
  genericName: string;
  setGenericName: (v: string) => void;
  brandName: string;
  setBrandName: (v: string) => void;
  brandNameAr: string;
  setBrandNameAr: (v: string) => void;
  strength: string;
  setStrength: (v: string) => void;
  dosageForm: string;
  setDosageForm: (v: string) => void;
  sfdaCode: string;
  setSfdaCode: (v: string) => void;
  drugClass: string;
  setDrugClass: (v: string) => void;
  allergyClasses: string;
  setAllergyClasses: (v: string) => void;
  onSaveDrug: () => void;
  archiveDrugTarget: FormularyDrugDto | null;
  setArchiveDrugTarget: (d: FormularyDrugDto | null) => void;
  onArchiveDrug: (d: FormularyDrugDto) => void;
  // Template sheet
  tmplSheetOpen: boolean;
  setTmplSheetOpen: (open: boolean) => void;
  editingTmpl: ClinicalNoteTemplateDto | null;
  tmplName: string;
  setTmplName: (v: string) => void;
  tmplNameAr: string;
  setTmplNameAr: (v: string) => void;
  tmplSpecialty: string;
  setTmplSpecialty: (v: string) => void;
  tmplSubjective: string;
  setTmplSubjective: (v: string) => void;
  tmplPlan: string;
  setTmplPlan: (v: string) => void;
  onSaveTemplate: () => void;
  deleteTmplTarget: ClinicalNoteTemplateDto | null;
  setDeleteTmplTarget: (t: ClinicalNoteTemplateDto | null) => void;
  onDeleteTemplate: () => void;
  // Questionnaire sheet
  questSheetOpen: boolean;
  setQuestSheetOpen: (open: boolean) => void;
  editingQuest: TriageQuestionnaireDto | null;
  questName: string;
  setQuestName: (v: string) => void;
  questNameAr: string;
  setQuestNameAr: (v: string) => void;
  questQuestionsText: string;
  setQuestQuestionsText: (v: string) => void;
  onSaveQuestionnaire: () => void;
  deleteQuestTarget: TriageQuestionnaireDto | null;
  setDeleteQuestTarget: (q: TriageQuestionnaireDto | null) => void;
  onDeleteQuestionnaire: () => void;
}

export function AdminCatalogSheets(p: AdminCatalogSheetsProps) {
  const { locale } = p;
  return (
    <>
      <M3BottomSheet
        open={p.drugSheetOpen}
        onClose={() => p.setDrugSheetOpen(false)}
        title={p.editingDrug ? L(locale, "Edit Medication", "تعديل الدواء") : L(locale, "Add Medication", "إضافة دواء")}
      >
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Generic Name", "الاسم العلمي")} value={p.genericName} onChange={(e) => p.setGenericName(e.target.value)} />
          <div className="grid gap-3 @min-[520px]:grid-cols-2">
            <M3TextField label={L(locale, "Brand Name (EN)", "الاسم التجاري")} value={p.brandName} onChange={(e) => p.setBrandName(e.target.value)} />
            <M3TextField label={L(locale, "Brand Name (AR)", "الاسم التجاري بالعربية")} value={p.brandNameAr} onChange={(e) => p.setBrandNameAr(e.target.value)} />
          </div>
          <div className="grid gap-3 @min-[520px]:grid-cols-2">
            <M3TextField label={L(locale, "Strength", "التركيز")} value={p.strength} onChange={(e) => p.setStrength(e.target.value)} placeholder="e.g. 500 mg" />
            <M3Select label={L(locale, "Dosage Form", "الشكل الدوائي")} value={p.dosageForm} onChange={(e) => p.setDosageForm(e.target.value)}>
              <option value="Tablet">{L(locale, "Tablet", "أقراص")}</option>
              <option value="Capsule">{L(locale, "Capsule", "كبسولات")}</option>
              <option value="Syrup">{L(locale, "Syrup", "شراب")}</option>
              <option value="Injection">{L(locale, "Injection", "حقن")}</option>
              <option value="Cream">{L(locale, "Cream / Ointment", "كريم / مرهم")}</option>
            </M3Select>
          </div>
          <div className="grid gap-3 @min-[520px]:grid-cols-2">
            <M3TextField label={L(locale, "SFDA / Reference Code", "رمز هيئة الدواء")} value={p.sfdaCode} onChange={(e) => p.setSfdaCode(e.target.value)} />
            <M3TextField label={L(locale, "Therapeutic Class", "التصنيف العلاجي")} value={p.drugClass} onChange={(e) => p.setDrugClass(e.target.value)} />
          </div>
          <M3TextField
            label={L(locale, "Allergy Warning Classes (comma-separated)", "فئات التحسس المتقاطع (مفصولة بفاصلة)")}
            value={p.allergyClasses}
            onChange={(e) => p.setAllergyClasses(e.target.value)}
            placeholder="e.g. Penicillin, Beta-Lactam"
          />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => p.setDrugSheetOpen(false)}>
              {L(locale, "Cancel", "إلغاء")}
            </M3Button>
            <M3Button variant="filled" fullWidth disabled={p.saving || !p.genericName.trim() || !p.strength.trim()} onClick={p.onSaveDrug}>
              {L(locale, "Save Medication", "حفظ")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3BottomSheet
        open={p.tmplSheetOpen}
        onClose={() => p.setTmplSheetOpen(false)}
        title={p.editingTmpl ? L(locale, "Edit Visit Note Template", "تعديل نموذج الملاحظات") : L(locale, "Add Visit Note Template", "إضافة نموذج ملاحظات")}
      >
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Template Name (EN)", "اسم النموذج")} value={p.tmplName} onChange={(e) => p.setTmplName(e.target.value)} />
          <M3TextField label={L(locale, "Template Name (AR)", "اسم النموذج بالعربية")} value={p.tmplNameAr} onChange={(e) => p.setTmplNameAr(e.target.value)} />
          <M3TextField label={L(locale, "Specialty Code", "رمز التخصص")} value={p.tmplSpecialty} onChange={(e) => p.setTmplSpecialty(e.target.value)} placeholder="e.g. CARD, DERM, PEDS" />
          <M3TextField label={L(locale, "Default Patient History Prompt", "نص التاريخ المرضي الافتراضي")} value={p.tmplSubjective} onChange={(e) => p.setTmplSubjective(e.target.value)} />
          <M3TextField label={L(locale, "Default Follow-Up Plan Prompt", "نص خطة المتابعة الافتراضية")} value={p.tmplPlan} onChange={(e) => p.setTmplPlan(e.target.value)} />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => p.setTmplSheetOpen(false)}>
              {L(locale, "Cancel", "إلغاء")}
            </M3Button>
            <M3Button variant="filled" fullWidth disabled={p.saving || !p.tmplName.trim()} onClick={p.onSaveTemplate}>
              {L(locale, "Save Template", "حفظ")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3BottomSheet
        open={p.questSheetOpen}
        onClose={() => p.setQuestSheetOpen(false)}
        title={p.editingQuest ? L(locale, "Edit Intake Questionnaire", "تعديل الاستبيان") : L(locale, "Add Intake Questionnaire", "إضافة استبيان")}
      >
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Questionnaire Name (EN)", "اسم الاستبيان")} value={p.questName} onChange={(e) => p.setQuestName(e.target.value)} />
          <M3TextField label={L(locale, "Questionnaire Name (AR)", "اسم الاستبيان بالعربية")} value={p.questNameAr} onChange={(e) => p.setQuestNameAr(e.target.value)} />
          <div className="flex w-full min-w-0 max-w-full flex-col gap-1.5">
            <label htmlFor="quest-lines" className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">
              {L(locale, "Questions (one per line)", "الأسئلة (سؤال في كل سطر)")}
            </label>
            <textarea
              id="quest-lines"
              rows={4}
              value={p.questQuestionsText}
              onChange={(e) => p.setQuestQuestionsText(e.target.value)}
              className="w-full min-w-0 rounded-m3-md border border-outline-variant bg-surface-container-lowest p-3 text-body-md text-on-surface outline-none transition-colors focus:border-2 focus:border-primary"
            />
          </div>
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => p.setQuestSheetOpen(false)}>
              {L(locale, "Cancel", "إلغاء")}
            </M3Button>
            <M3Button variant="filled" fullWidth disabled={p.saving || !p.questName.trim() || !p.questQuestionsText.trim()} onClick={p.onSaveQuestionnaire}>
              {L(locale, "Save Questionnaire", "حفظ")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>

      <M3Dialog
        open={p.archiveDrugTarget !== null}
        onClose={() => p.setArchiveDrugTarget(null)}
        icon="warning"
        destructive
        title={L(locale, "Archive Medication?", "أرشفة الدواء؟")}
        confirmLabel={L(locale, "Archive", "أرشفة")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => {
          if (p.archiveDrugTarget) p.onArchiveDrug(p.archiveDrugTarget);
        }}
      >
        <p>{L(locale, `Archiving "${p.archiveDrugTarget?.generic_name}" prevents clinicians from selecting it on new prescriptions.`, `أرشفة "${p.archiveDrugTarget?.generic_name}" تمنع اختياره في الوصفات الجديدة مع الحفاظ على السجل السابق.`)}</p>
      </M3Dialog>

      <M3Dialog
        open={p.deleteTmplTarget !== null}
        onClose={() => p.setDeleteTmplTarget(null)}
        icon="warning"
        destructive
        title={L(locale, "Delete Visit Note Template?", "حذف نموذج الملاحظات؟")}
        confirmLabel={L(locale, "Delete", "حذف")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={p.onDeleteTemplate}
      >
        <p>{L(locale, `Remove "${p.deleteTmplTarget?.name}" from active clinic templates? Existing signed notes are unaffected.`, `إزالة "${p.deleteTmplTarget?.name}" من النماذج النشطة؟ لن تتأثر الملاحظات الموقعة سابقًا.`)}</p>
      </M3Dialog>

      <M3Dialog
        open={p.deleteQuestTarget !== null}
        onClose={() => p.setDeleteQuestTarget(null)}
        icon="warning"
        destructive
        title={L(locale, "Delete Questionnaire?", "حذف الاستبيان؟")}
        confirmLabel={L(locale, "Delete", "حذف")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={p.onDeleteQuestionnaire}
      >
        <p>{L(locale, `Remove "${p.deleteQuestTarget?.name}" from pre-visit intake forms?`, `إزالة "${p.deleteQuestTarget?.name}" من نماذج الفرز قبل الزيارة؟`)}</p>
      </M3Dialog>
    </>
  );
}

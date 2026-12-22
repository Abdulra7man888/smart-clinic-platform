"use client";

import React from "react";
import {
  M3ActionMenu,
  M3Badge,
  M3Button,
  M3ResponsiveTable,
  M3StateView,
  M3StatusBadge,
} from "@/components/m3";
import type {
  ClinicalNoteTemplateDto,
  FormularyDrugDto,
  TriageQuestionnaireDto,
} from "@/lib/clinical-api";
import type { CursorPageMeta } from "@/features/identity-tenancy/types";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

export interface AdminCatalogTablesProps {
  locale: "en" | "ar";
  isPlatformAdmin: boolean;
  tab: "drugs" | "templates" | "questionnaires";
  drugs: FormularyDrugDto[];
  drugsMeta: CursorPageMeta | null;
  templates: ClinicalNoteTemplateDto[];
  questionnaires: TriageQuestionnaireDto[];
  onLoadMoreDrugs: (cursor: string) => void;
  onCreateDrug: () => void;
  onEditDrug: (d: FormularyDrugDto) => void;
  onArchiveDrug: (d: FormularyDrugDto) => void;
  onRestoreDrug: (d: FormularyDrugDto) => void;
  onCreateTemplate: () => void;
  onEditTemplate: (t: ClinicalNoteTemplateDto) => void;
  onDeleteTemplate: (t: ClinicalNoteTemplateDto) => void;
  onCreateQuestionnaire: () => void;
  onEditQuestionnaire: (q: TriageQuestionnaireDto) => void;
  onDeleteQuestionnaire: (q: TriageQuestionnaireDto) => void;
}

export function AdminCatalogTables(p: AdminCatalogTablesProps) {
  const { locale } = p;
  const canEditScope = (clinicId: string | null) => clinicId !== null || p.isPlatformAdmin;

  if (p.tab === "drugs") {
    if (p.drugs.length === 0) {
      return (
        <M3StateView
          variant="empty"
          title={L(locale, "No medications found", "لا توجد أدوية مطابقة")}
          description={L(
            locale,
            "Add medications to your clinic formulary so doctors can prescribe them safely.",
            "أضف الأدوية إلى دليل العيادة ليتمكن الأطباء من وصفها بأمان.",
          )}
          actionLabel={L(locale, "Add Medication", "إضافة دواء")}
          onAction={p.onCreateDrug}
        />
      );
    }
    return (
      <>
        <M3ResponsiveTable
          ariaLabel={L(locale, "Medication catalog", "دليل الأدوية")}
          columns={[
            L(locale, "Medication", "الدواء"),
            L(locale, "Reference Code", "الرمز المرجعي"),
            L(locale, "Class", "التصنيف"),
            L(locale, "Status", "الحالة"),
            L(locale, "Actions", "إجراءات"),
          ]}
          rows={p.drugs.map((d) => ({
            id: d.id,
            cells: [
              `${d.generic_name} ${d.strength}${d.brand_name ? ` (${d.brand_name})` : ""}`,
              d.sfda_code ?? d.rxnorm_code ?? "—",
              d.drug_class ?? d.dosage_form,
              <M3StatusBadge key={`st-${d.id}`} status={d.is_active ? "Active" : "Voided"} locale={locale} />,
              canEditScope(d.clinic_id) ? (
                <M3ActionMenu
                  key={`act-${d.id}`}
                  ariaLabel={L(locale, `Actions for ${d.generic_name}`, `إجراءات ${d.generic_name}`)}
                  items={[
                    { id: "edit", label: L(locale, "Edit Medication", "تعديل الدواء"), icon: "edit", onClick: () => p.onEditDrug(d) },
                    d.is_active
                      ? { id: "archive", label: L(locale, "Archive Medication", "أرشفة الدواء"), icon: "delete", danger: true, onClick: () => p.onArchiveDrug(d) }
                      : { id: "restore", label: L(locale, "Restore Medication", "استعادة الدواء"), icon: "check_circle", onClick: () => p.onRestoreDrug(d) },
                  ]}
                />
              ) : (
                <M3Badge key={`ro-${d.id}`} tone="neutral">
                  {L(locale, "Default", "افتراضي")}
                </M3Badge>
              ),
            ],
          }))}
        />
        {p.drugsMeta?.has_more && p.drugsMeta.next_cursor && (
          <div className="flex justify-center">
            <M3Button variant="outlined" onClick={() => p.onLoadMoreDrugs(p.drugsMeta!.next_cursor!)}>
              {L(locale, "Load More Medications", "تحميل المزيد من الأدوية")}
            </M3Button>
          </div>
        )}
      </>
    );
  }

  if (p.tab === "templates") {
    if (p.templates.length === 0) {
      return (
        <M3StateView
          variant="empty"
          title={L(locale, "No visit note templates yet", "لا توجد نماذج ملاحظات بعد")}
          description={L(locale, "Create specialty templates to speed up clinical documentation.", "أنشئ نماذج تخصصية لتسريع توثيق الزيارات.")}
          actionLabel={L(locale, "Add Note Template", "إضافة نموذج")}
          onAction={p.onCreateTemplate}
        />
      );
    }
    return (
      <M3ResponsiveTable
        ariaLabel={L(locale, "Visit note templates", "نماذج الملاحظات")}
        columns={[
          L(locale, "Template Name", "اسم النموذج"),
          L(locale, "Specialty", "التخصص"),
          L(locale, "Scope", "النطاق"),
          L(locale, "Status", "الحالة"),
          L(locale, "Actions", "إجراءات"),
        ]}
        rows={p.templates.map((t) => ({
          id: t.id,
          cells: [
            locale === "ar" && t.name_ar ? t.name_ar : t.name,
            t.specialty_code ?? L(locale, "General", "عام"),
            <M3Badge key={`sc-${t.id}`} tone={t.clinic_id ? "primary" : "neutral"}>
              {t.clinic_id ? L(locale, "Clinic", "العيادة") : L(locale, "Default", "افتراضي")}
            </M3Badge>,
            <M3StatusBadge key={`ts-${t.id}`} status={t.is_active ? "Active" : "Voided"} locale={locale} />,
            canEditScope(t.clinic_id) ? (
              <M3ActionMenu
                key={`ta-${t.id}`}
                ariaLabel={L(locale, `Actions for ${t.name}`, `إجراءات ${t.name}`)}
                items={[
                  { id: "edit", label: L(locale, "Edit Template", "تعديل النموذج"), icon: "edit", onClick: () => p.onEditTemplate(t) },
                  { id: "delete", label: L(locale, "Delete Template", "حذف النموذج"), icon: "delete", danger: true, onClick: () => p.onDeleteTemplate(t) },
                ]}
              />
            ) : (
              <M3Badge key={`tro-${t.id}`} tone="neutral">
                {L(locale, "Read-Only", "قراءة فقط")}
              </M3Badge>
            ),
          ],
        }))}
      />
    );
  }

  if (p.questionnaires.length === 0) {
    return (
      <M3StateView
        variant="empty"
        title={L(locale, "No intake questionnaires yet", "لا توجد استبيانات فرز بعد")}
        description={L(locale, "Create pre-visit intake forms patients complete before their appointment.", "أنشئ استبيانات يعبئها المريض قبل الموعد.")}
        actionLabel={L(locale, "Add Questionnaire", "إضافة استبيان")}
        onAction={p.onCreateQuestionnaire}
      />
    );
  }

  return (
    <M3ResponsiveTable
      ariaLabel={L(locale, "Intake questionnaires", "استبيانات الفرز")}
      columns={[
        L(locale, "Questionnaire", "الاستبيان"),
        L(locale, "Version", "الإصدار"),
        L(locale, "Questions", "الأسئلة"),
        L(locale, "Status", "الحالة"),
        L(locale, "Actions", "إجراءات"),
      ]}
      rows={p.questionnaires.map((item) => ({
        id: item.id,
        cells: [
          locale === "ar" && item.name_ar ? item.name_ar : item.name,
          `v${item.version}`,
          String(item.questions_schema.length),
          <M3StatusBadge key={`qs-${item.id}`} status={item.is_active ? "Active" : "Voided"} locale={locale} />,
          canEditScope(item.clinic_id) ? (
            <M3ActionMenu
              key={`qa-${item.id}`}
              ariaLabel={L(locale, `Actions for ${item.name}`, `إجراءات ${item.name}`)}
              items={[
                { id: "edit", label: L(locale, "Edit Questionnaire", "تعديل الاستبيان"), icon: "edit", onClick: () => p.onEditQuestionnaire(item) },
                { id: "delete", label: L(locale, "Delete Questionnaire", "حذف الاستبيان"), icon: "delete", danger: true, onClick: () => p.onDeleteQuestionnaire(item) },
              ]}
            />
          ) : (
            <M3Badge key={`qro-${item.id}`} tone="neutral">
              {L(locale, "Read-Only", "قراءة فقط")}
            </M3Badge>
          ),
        ],
      }))}
    />
  );
}

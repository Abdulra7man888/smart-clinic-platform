"use client";

import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  M3Button,
  M3Chip,
  M3StateView,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import type {
  ClinicalNoteTemplateDto,
  ClinicalNoteTemplateInputDto,
  FormularyDrugDto,
  FormularyDrugInputDto,
  TriageQuestionnaireDto,
  TriageQuestionnaireInputDto,
} from "@/lib/clinical-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import type { CursorPageMeta } from "@/features/identity-tenancy/types";
import { AdminCatalogSheets } from "./AdminCatalogSheets";
import { AdminCatalogTables } from "./AdminCatalogTables";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);
type CatalogTab = "drugs" | "templates" | "questionnaires";

/**
 * SCR-059 — Admin Clinical Catalogs (`/admin/catalog`):
 * Formulary Drugs, Specialty Visit Note Templates, and Pre-Visit Questionnaires.
 */
export function AdminCatalogScreen() {
  const { locale } = useI18n();
  const { accessToken, user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { showToast } = useToast();

  const [tab, setTab] = useState<CatalogTab>("drugs");
  const [query, setQuery] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const [drugs, setDrugs] = useState<FormularyDrugDto[]>([]);
  const [drugsMeta, setDrugsMeta] = useState<CursorPageMeta | null>(null);
  const [templates, setTemplates] = useState<ClinicalNoteTemplateDto[]>([]);
  const [questionnaires, setQuestionnaires] = useState<TriageQuestionnaireDto[]>([]);

  const [drugSheetOpen, setDrugSheetOpen] = useState(false);
  const [editingDrug, setEditingDrug] = useState<FormularyDrugDto | null>(null);
  const [genericName, setGenericName] = useState("");
  const [brandName, setBrandName] = useState("");
  const [brandNameAr, setBrandNameAr] = useState("");
  const [strength, setStrength] = useState("");
  const [dosageForm, setDosageForm] = useState("Tablet");
  const [sfdaCode, setSfdaCode] = useState("");
  const [drugClass, setDrugClass] = useState("");
  const [allergyClasses, setAllergyClasses] = useState("");
  const [archiveDrugTarget, setArchiveDrugTarget] = useState<FormularyDrugDto | null>(null);

  const [tmplSheetOpen, setTmplSheetOpen] = useState(false);
  const [editingTmpl, setEditingTmpl] = useState<ClinicalNoteTemplateDto | null>(null);
  const [tmplName, setTmplName] = useState("");
  const [tmplNameAr, setTmplNameAr] = useState("");
  const [tmplSpecialty, setTmplSpecialty] = useState("");
  const [tmplSubjective, setTmplSubjective] = useState("");
  const [tmplPlan, setTmplPlan] = useState("");
  const [deleteTmplTarget, setDeleteTmplTarget] = useState<ClinicalNoteTemplateDto | null>(null);

  const [questSheetOpen, setQuestSheetOpen] = useState(false);
  const [editingQuest, setEditingQuest] = useState<TriageQuestionnaireDto | null>(null);
  const [questName, setQuestName] = useState("");
  const [questNameAr, setQuestNameAr] = useState("");
  const [questQuestionsText, setQuestQuestionsText] = useState("");
  const [deleteQuestTarget, setDeleteQuestTarget] = useState<TriageQuestionnaireDto | null>(null);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadCatalogs = useCallback(
    async (drugCursor?: string | null, appendDrugs = false) => {
      if (isHydrating || !accessToken) {
        setLoading(false);
        return;
      }
      setLoading(true);
      setError(null);
      try {
        const ctx = headersRef.current();
        if (appendDrugs && drugCursor) {
          const res = await apiRequest<{ data: FormularyDrugDto[]; meta: CursorPageMeta }>(
            `/admin/formulary-drugs?cursor=${encodeURIComponent(drugCursor)}&limit=50`,
            { ctx, onTokenRefreshed: applyAuthRef.current },
          );
          setDrugs((prev) => [...prev, ...res.data.data]);
          setDrugsMeta(res.data.meta);
        } else {
          const [drugsRes, tmplsRes, questsRes] = await Promise.all([
            apiRequest<{ data: FormularyDrugDto[]; meta: CursorPageMeta }>(
              "/admin/formulary-drugs?limit=50",
              { ctx, onTokenRefreshed: applyAuthRef.current },
            ),
            apiRequest<{ data: ClinicalNoteTemplateDto[] }>("/admin/clinical-note-templates", {
              ctx,
              onTokenRefreshed: applyAuthRef.current,
            }),
            apiRequest<{ data: TriageQuestionnaireDto[] }>("/admin/triage-questionnaires", {
              ctx,
              onTokenRefreshed: applyAuthRef.current,
            }),
          ]);
          setDrugs(drugsRes.data.data);
          setDrugsMeta(drugsRes.data.meta);
          setTemplates(tmplsRes.data.data);
          setQuestionnaires(questsRes.data.data);
        }
      } catch (err) {
        setError(humanizeApiError(err, locale).detail);
      } finally {
        setLoading(false);
      }
    },
    [accessToken, isHydrating, locale],
  );

  useEffect(() => {
    void loadCatalogs(null, false);
  }, [activeClinicId, loadCatalogs]);

  const q = query.trim().toLowerCase();
  const visibleDrugs = useMemo(
    () =>
      drugs.filter(
        (d) =>
          !q ||
          `${d.generic_name} ${d.brand_name ?? ""} ${d.brand_name_ar ?? ""} ${d.sfda_code ?? ""} ${d.drug_class ?? ""}`
            .toLowerCase()
            .includes(q),
      ),
    [drugs, q],
  );
  const visibleTemplates = useMemo(
    () => templates.filter((t) => !q || `${t.name} ${t.name_ar ?? ""} ${t.specialty_code ?? ""}`.toLowerCase().includes(q)),
    [templates, q],
  );
  const visibleQuestionnaires = useMemo(
    () => questionnaires.filter((item) => !q || `${item.name} ${item.name_ar ?? ""}`.toLowerCase().includes(q)),
    [questionnaires, q],
  );

  const openCreateDrug = () => {
    setEditingDrug(null);
    setGenericName("");
    setBrandName("");
    setBrandNameAr("");
    setStrength("");
    setDosageForm("Tablet");
    setSfdaCode("");
    setDrugClass("");
    setAllergyClasses("");
    setDrugSheetOpen(true);
  };

  const openEditDrug = (d: FormularyDrugDto) => {
    setEditingDrug(d);
    setGenericName(d.generic_name);
    setBrandName(d.brand_name ?? "");
    setBrandNameAr(d.brand_name_ar ?? "");
    setStrength(d.strength);
    setDosageForm(d.dosage_form);
    setSfdaCode(d.sfda_code ?? "");
    setDrugClass(d.drug_class ?? "");
    setAllergyClasses(d.allergy_cross_reactivity_classes.join(", "));
    setDrugSheetOpen(true);
  };

  const saveDrug = async () => {
    if (!genericName.trim() || !strength.trim()) return;
    setSaving(true);
    try {
      const payload: FormularyDrugInputDto = {
        generic_name: genericName.trim(),
        brand_name: brandName.trim() || null,
        brand_name_ar: brandNameAr.trim() || null,
        strength: strength.trim(),
        dosage_form: dosageForm.trim() || "Tablet",
        route: editingDrug?.route ?? "Oral",
        sfda_code: sfdaCode.trim() || null,
        drug_class: drugClass.trim() || null,
        allergy_cross_reactivity_classes: allergyClasses.split(",").map((s) => s.trim()).filter(Boolean),
        is_controlled_substance: editingDrug?.is_controlled_substance ?? false,
        is_active: editingDrug?.is_active ?? true,
      };
      if (editingDrug) {
        const res = await apiRequest<FormularyDrugDto>(`/admin/formulary-drugs/${editingDrug.id}`, {
          method: "PATCH",
          body: payload,
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        });
        setDrugs((prev) => prev.map((x) => (x.id === res.data.id ? res.data : x)));
        showToast(L(locale, "Medication updated in catalog", "تم تحديث الدواء في الدليل"));
      } else {
        const res = await apiRequest<FormularyDrugDto>("/admin/formulary-drugs", {
          method: "POST",
          body: payload,
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        });
        setDrugs((prev) => [res.data, ...prev]);
        showToast(L(locale, "Medication added to catalog", "تمت إضافة الدواء للدليل"));
      }
      setDrugSheetOpen(false);
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSaving(false);
    }
  };

  const toggleDrugActive = async (drug: FormularyDrugDto, nextActive: boolean) => {
    setSaving(true);
    try {
      const payload: FormularyDrugInputDto = {
        generic_name: drug.generic_name,
        brand_name: drug.brand_name,
        brand_name_ar: drug.brand_name_ar,
        active_ingredients: drug.active_ingredients,
        rxnorm_code: drug.rxnorm_code,
        atc_code: drug.atc_code,
        sfda_code: drug.sfda_code,
        strength: drug.strength,
        dosage_form: drug.dosage_form,
        route: drug.route,
        drug_class: drug.drug_class,
        allergy_cross_reactivity_classes: drug.allergy_cross_reactivity_classes,
        is_controlled_substance: drug.is_controlled_substance,
        is_active: nextActive,
      };
      const res = await apiRequest<FormularyDrugDto>(`/admin/formulary-drugs/${drug.id}`, {
        method: "PATCH",
        body: payload,
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setDrugs((prev) => prev.map((x) => (x.id === res.data.id ? res.data : x)));
      showToast(
        nextActive
          ? L(locale, `Reactivated ${drug.generic_name}`, `تم إعادة تفعيل ${drug.generic_name}`)
          : L(locale, `Archived ${drug.generic_name}`, `تمت أرشفة ${drug.generic_name}`),
      );
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSaving(false);
      setArchiveDrugTarget(null);
    }
  };

  const openCreateTemplate = () => {
    setEditingTmpl(null);
    setTmplName("");
    setTmplNameAr("");
    setTmplSpecialty("");
    setTmplSubjective("");
    setTmplPlan("");
    setTmplSheetOpen(true);
  };

  const openEditTemplate = (t: ClinicalNoteTemplateDto) => {
    setEditingTmpl(t);
    setTmplName(t.name);
    setTmplNameAr(t.name_ar ?? "");
    setTmplSpecialty(t.specialty_code ?? "");
    setTmplSubjective(String(t.default_soap_sections?.subjective ?? ""));
    setTmplPlan(String(t.default_soap_sections?.plan ?? ""));
    setTmplSheetOpen(true);
  };

  const saveTemplate = async () => {
    if (!tmplName.trim()) return;
    setSaving(true);
    try {
      const payload: ClinicalNoteTemplateInputDto = {
        name: tmplName.trim(),
        name_ar: tmplNameAr.trim() || null,
        specialty_code: tmplSpecialty.trim() || null,
        template_schema: editingTmpl?.template_schema ?? {},
        default_soap_sections: {
          subjective: tmplSubjective.trim(),
          objective: String(editingTmpl?.default_soap_sections?.objective ?? ""),
          assessment: String(editingTmpl?.default_soap_sections?.assessment ?? ""),
          plan: tmplPlan.trim(),
        },
        is_active: editingTmpl?.is_active ?? true,
      };
      if (editingTmpl) {
        const res = await apiRequest<ClinicalNoteTemplateDto>(
          `/admin/clinical-note-templates/${editingTmpl.id}`,
          { method: "PATCH", body: payload, ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
        );
        setTemplates((prev) => prev.map((x) => (x.id === res.data.id ? res.data : x)));
        showToast(L(locale, "Visit note template updated", "تم تحديث نموذج الملاحظات"));
      } else {
        const res = await apiRequest<ClinicalNoteTemplateDto>("/admin/clinical-note-templates", {
          method: "POST",
          body: payload,
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        });
        setTemplates((prev) => [res.data, ...prev]);
        showToast(L(locale, "Visit note template created", "تم إنشاء نموذج الملاحظات"));
      }
      setTmplSheetOpen(false);
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSaving(false);
    }
  };

  const confirmDeleteTemplate = async () => {
    if (!deleteTmplTarget) return;
    setSaving(true);
    try {
      await apiRequest(`/admin/clinical-note-templates/${deleteTmplTarget.id}`, {
        method: "DELETE",
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setTemplates((prev) => prev.filter((x) => x.id !== deleteTmplTarget.id));
      showToast(L(locale, "Visit note template removed", "تم حذف نموذج الملاحظات"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSaving(false);
      setDeleteTmplTarget(null);
    }
  };

  const openCreateQuestionnaire = () => {
    setEditingQuest(null);
    setQuestName("");
    setQuestNameAr("");
    setQuestQuestionsText("How long have you had these symptoms?\nAre you taking any daily medications?");
    setQuestSheetOpen(true);
  };

  const openEditQuestionnaire = (item: TriageQuestionnaireDto) => {
    setEditingQuest(item);
    setQuestName(item.name);
    setQuestNameAr(item.name_ar ?? "");
    const lines = item.questions_schema
      .map((entry) => String(entry.label ?? entry.question ?? entry.id ?? ""))
      .filter(Boolean);
    setQuestQuestionsText(lines.join("\n"));
    setQuestSheetOpen(true);
  };

  const saveQuestionnaire = async () => {
    const questions = questQuestionsText
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean)
      .map((label, idx) => ({ id: `q${idx + 1}`, label, type: "text", required: idx === 0 }));
    if (!questName.trim() || questions.length === 0) return;
    setSaving(true);
    try {
      const payload: TriageQuestionnaireInputDto = {
        name: questName.trim(),
        name_ar: questNameAr.trim() || null,
        questions_schema: questions,
        is_active: editingQuest?.is_active ?? true,
      };
      if (editingQuest) {
        const res = await apiRequest<TriageQuestionnaireDto>(
          `/admin/triage-questionnaires/${editingQuest.id}`,
          { method: "PATCH", body: payload, ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
        );
        setQuestionnaires((prev) => prev.map((x) => (x.id === res.data.id ? res.data : x)));
        showToast(L(locale, "Pre-visit questionnaire updated", "تم تحديث استبيان ما قبل الزيارة"));
      } else {
        const res = await apiRequest<TriageQuestionnaireDto>("/admin/triage-questionnaires", {
          method: "POST",
          body: payload,
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        });
        setQuestionnaires((prev) => [res.data, ...prev]);
        showToast(L(locale, "Pre-visit questionnaire created", "تم إنشاء استبيان ما قبل الزيارة"));
      }
      setQuestSheetOpen(false);
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSaving(false);
    }
  };

  const confirmDeleteQuestionnaire = async () => {
    if (!deleteQuestTarget) return;
    setSaving(true);
    try {
      await apiRequest(`/admin/triage-questionnaires/${deleteQuestTarget.id}`, {
        method: "DELETE",
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setQuestionnaires((prev) => prev.filter((x) => x.id !== deleteQuestTarget.id));
      showToast(L(locale, "Questionnaire removed", "تم حذف الاستبيان"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSaving(false);
      setDeleteQuestTarget(null);
    }
  };

  const handlePrimaryAdd = () => {
    if (tab === "drugs") openCreateDrug();
    else if (tab === "templates") openCreateTemplate();
    else openCreateQuestionnaire();
  };

  return (
    <M3AppShell title={L(locale, "Clinical Catalogs", "الأدلة السريرية")} activePath="/admin/catalog">
      <div className="grid min-w-0 max-w-full gap-4">
        <div className="flex flex-wrap items-center gap-2" role="tablist">
          <M3Chip variant="filter" icon="medication" selected={tab === "drugs"} onClick={() => setTab("drugs")}>
            {L(locale, `Medications (${drugs.length})`, `الأدوية (${drugs.length})`)}
          </M3Chip>
          <M3Chip variant="filter" icon="assignment" selected={tab === "templates"} onClick={() => setTab("templates")}>
            {L(locale, `Visit Note Templates (${templates.length})`, `نماذج الملاحظات (${templates.length})`)}
          </M3Chip>
          <M3Chip variant="filter" icon="check_circle" selected={tab === "questionnaires"} onClick={() => setTab("questionnaires")}>
            {L(locale, `Intake Questionnaires (${questionnaires.length})`, `استبيانات الفرز (${questionnaires.length})`)}
          </M3Chip>
        </div>

        <div className="flex min-w-0 flex-wrap items-end justify-between gap-3">
          <div className="min-w-0 flex-1 basis-full @min-[520px]:basis-[220px]">
            <M3TextField
              label={L(locale, "Search Clinical Catalog", "بحث في الدليل السريري")}
              leadingIcon="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>
          <M3Button variant="filled" icon="add" onClick={handlePrimaryAdd}>
            {tab === "drugs"
              ? L(locale, "Add Medication", "إضافة دواء")
              : tab === "templates"
                ? L(locale, "Add Note Template", "إضافة نموذج")
                : L(locale, "Add Questionnaire", "إضافة استبيان")}
          </M3Button>
        </div>

        {loading && drugs.length === 0 && templates.length === 0 && questionnaires.length === 0 ? (
          <M3StateView variant="loading" title={L(locale, "Loading clinical catalogs…", "جارٍ تحميل الأدلة السريرية…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadCatalogs(null, false)} />
        ) : (
          <AdminCatalogTables
            locale={locale}
            isPlatformAdmin={Boolean(user?.is_platform_admin)}
            tab={tab}
            drugs={visibleDrugs}
            drugsMeta={drugsMeta}
            templates={visibleTemplates}
            questionnaires={visibleQuestionnaires}
            onLoadMoreDrugs={(cursor) => void loadCatalogs(cursor, true)}
            onCreateDrug={openCreateDrug}
            onEditDrug={openEditDrug}
            onArchiveDrug={setArchiveDrugTarget}
            onRestoreDrug={(d) => void toggleDrugActive(d, true)}
            onCreateTemplate={openCreateTemplate}
            onEditTemplate={openEditTemplate}
            onDeleteTemplate={setDeleteTmplTarget}
            onCreateQuestionnaire={openCreateQuestionnaire}
            onEditQuestionnaire={openEditQuestionnaire}
            onDeleteQuestionnaire={setDeleteQuestTarget}
          />
        )}
      </div>

      <AdminCatalogSheets
        locale={locale}
        saving={saving}
        drugSheetOpen={drugSheetOpen}
        setDrugSheetOpen={setDrugSheetOpen}
        editingDrug={editingDrug}
        genericName={genericName}
        setGenericName={setGenericName}
        brandName={brandName}
        setBrandName={setBrandName}
        brandNameAr={brandNameAr}
        setBrandNameAr={setBrandNameAr}
        strength={strength}
        setStrength={setStrength}
        dosageForm={dosageForm}
        setDosageForm={setDosageForm}
        sfdaCode={sfdaCode}
        setSfdaCode={setSfdaCode}
        drugClass={drugClass}
        setDrugClass={setDrugClass}
        allergyClasses={allergyClasses}
        setAllergyClasses={setAllergyClasses}
        onSaveDrug={() => void saveDrug()}
        archiveDrugTarget={archiveDrugTarget}
        setArchiveDrugTarget={setArchiveDrugTarget}
        onArchiveDrug={(d) => void toggleDrugActive(d, false)}
        tmplSheetOpen={tmplSheetOpen}
        setTmplSheetOpen={setTmplSheetOpen}
        editingTmpl={editingTmpl}
        tmplName={tmplName}
        setTmplName={setTmplName}
        tmplNameAr={tmplNameAr}
        setTmplNameAr={setTmplNameAr}
        tmplSpecialty={tmplSpecialty}
        setTmplSpecialty={setTmplSpecialty}
        tmplSubjective={tmplSubjective}
        setTmplSubjective={setTmplSubjective}
        tmplPlan={tmplPlan}
        setTmplPlan={setTmplPlan}
        onSaveTemplate={() => void saveTemplate()}
        deleteTmplTarget={deleteTmplTarget}
        setDeleteTmplTarget={setDeleteTmplTarget}
        onDeleteTemplate={() => void confirmDeleteTemplate()}
        questSheetOpen={questSheetOpen}
        setQuestSheetOpen={setQuestSheetOpen}
        editingQuest={editingQuest}
        questName={questName}
        setQuestName={setQuestName}
        questNameAr={questNameAr}
        setQuestNameAr={setQuestNameAr}
        questQuestionsText={questQuestionsText}
        setQuestQuestionsText={setQuestQuestionsText}
        onSaveQuestionnaire={() => void saveQuestionnaire()}
        deleteQuestTarget={deleteQuestTarget}
        setDeleteQuestTarget={setDeleteQuestTarget}
        onDeleteQuestionnaire={() => void confirmDeleteQuestionnaire()}
      />
    </M3AppShell>
  );
}

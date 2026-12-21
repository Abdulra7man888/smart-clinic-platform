"use client";

import React, { createContext, useContext, useEffect, useMemo, useState } from "react";

export type Locale = "en" | "ar";

const DICTIONARY: Record<Locale, Record<string, string>> = {
  en: {
    "app.brand": "Al-Shifa Smart Clinic",
    "app.subtitle": "Clinical Operations & Telemedicine",
    "nav.patient": "Patient Portal",
    "nav.doctor": "Doctor Console",
    "nav.nurse": "Nurse Workspace",
    "nav.reception": "Receptionist",
    "nav.billing": "Billing",
    "nav.admin": "Admin Governance",
    "nav.account": "Account & Security",
    "nav.signOut": "Sign Out",
    "nav.signIn": "Sign In",
    "nav.signUp": "Create Account",
    "auth.loginTitle": "Sign in to Al-Shifa",
    "auth.loginSubtitle": "Zero-trust clinical portal for patients, doctors, and clinic staff.",
    "auth.identifier": "Email or Mobile (+966...)",
    "auth.password": "Password",
    "auth.signInBtn": "Sign In",
    "auth.forgotPassword": "Forgot password?",
    "auth.createAccount": "New patient? Create account",
    "auth.mfaPrompt": "Enter 6-digit authenticator or backup code",
    "auth.mfaVerifyBtn": "Verify & Continue",
    "auth.ssoDivider": "Or continue with SSO",
    "auth.signupTitle": "Create Patient Account",
    "auth.signupSubtitle": "Register securely and verify your contact via 6-digit OTP.",
    "auth.fullName": "Full Name (English)",
    "auth.fullNameAr": "Full Name (Arabic — Optional)",
    "auth.email": "Email Address",
    "auth.phone": "Mobile Number (E.164)",
    "auth.otpTitle": "Verify Your 6-Digit Code",
    "auth.otpCode": "6-Digit Verification Code",
    "auth.otpVerifyBtn": "Verify & Activate Account",
    "auth.otpResendBtn": "Resend Code",
    "auth.resetTitle": "Reset Password",
    "auth.resetSubtitle": "Request a one-time reset code without revealing account existence.",
    "consent.title": "Digital Consent Required",
    "consent.subtitle": "Review and accept mandatory clinical & privacy policies before continuing.",
    "consent.acceptBtn": "Sign & Continue",
    "bg.banner": "BREAK-GLASS READ-ONLY EHR ACTIVE — All PHI reads are audited",
    "bg.revokeBtn": "End Break-Glass Now",
    "bg.title": "Access Denied (403) & Emergency Break-Glass",
    "bg.lookupBtn": "Lookup Patient (Audited)",
    "bg.activateBtn": "Activate Read-Only Break-Glass",
    "account.title": "Account Settings, MFA & Active Sessions",
    "common.loading": "Loading...",
    "common.save": "Save Changes",
    "common.cancel": "Cancel",
    "common.theme": "Theme",
    "common.language": "العربية",
  },
  ar: {
    "app.brand": "عيادات الشفاء الذكية",
    "app.subtitle": "العمليات السريرية والطب الاتصالي",
    "nav.patient": "بوابة المريض",
    "nav.doctor": "لوحة الطبيب",
    "nav.nurse": "مساحة التمريض",
    "nav.reception": "الاستقبال",
    "nav.billing": "الفوترة والتأمين",
    "nav.admin": "إدارة العيادة",
    "nav.account": "الحساب والأمان",
    "nav.signOut": "تسجيل الخروج",
    "nav.signIn": "تسجيل الدخول",
    "nav.signUp": "إنشاء حساب",
    "auth.loginTitle": "تسجيل الدخول إلى الشفاء",
    "auth.loginSubtitle": "بوابة سريرية آمنة للمرضى والأطباء والطاقم الإداري.",
    "auth.identifier": "البريد الإلكتروني أو رقم الجوال",
    "auth.password": "كلمة المرور",
    "auth.signInBtn": "تسجيل الدخول",
    "auth.forgotPassword": "نسيت كلمة المرور؟",
    "auth.createAccount": "مريض جديد؟ أنشئ حسابك",
    "auth.mfaPrompt": "أدخل رمز المصادقة الثنائية (6 أرقام) أو رمز الاسترداد",
    "auth.mfaVerifyBtn": "تحقق ومتابعة",
    "auth.ssoDivider": "أو المتابعة عبر الدخول الموحد",
    "auth.signupTitle": "إنشاء حساب مريض جديد",
    "auth.signupSubtitle": "سجل بأمان وتحقق من هويتك برمز التحقق المكون من 6 أرقام.",
    "auth.fullName": "الاسم الكامل (بالإنجليزية)",
    "auth.fullNameAr": "الاسم الكامل (بالعربية — اختياري)",
    "auth.email": "البريد الإلكتروني",
    "auth.phone": "رقم الجوال (E.164)",
    "auth.otpTitle": "تأكيد رمز التحقق (6 أرقام)",
    "auth.otpCode": "رمز التحقق",
    "auth.otpVerifyBtn": "تفعيل الحساب والمتابعة",
    "auth.otpResendBtn": "إعادة إرسال الرمز",
    "auth.resetTitle": "إعادة تعيين كلمة المرور",
    "auth.resetSubtitle": "اطلب رمز استعادة لمرة واحدة لتحديث كلمة المرور بأمان.",
    "consent.title": "الموافقة الرقمية الإلزامية",
    "consent.subtitle": "يرجى مراجعة سياسات الطب الاتصالي والخصوصية والموافقة عليها للمتابعة.",
    "consent.acceptBtn": "توقيع ومتابعة",
    "bg.banner": "الوصول الطارئ للقراءة فقط نشط — يتم تدقيق جميع عمليات القراءة",
    "bg.revokeBtn": "إنهاء الوصول الطارئ فوراً",
    "bg.title": "تم رفض الوصول (403) والوصول الطارئ",
    "bg.lookupBtn": "بحث طارئ عن المريض (مُدقق)",
    "bg.activateBtn": "تفعيل الوصول الطارئ للقراءة فقط",
    "account.title": "إعدادات الحساب والمصادقة الثنائية والجلسات",
    "common.loading": "جارٍ التحميل...",
    "common.save": "حفظ التغييرات",
    "common.cancel": "إلغاء",
    "common.theme": "المظهر",
    "common.language": "English",
  },
};

interface I18nContextValue {
  locale: Locale;
  dir: "ltr" | "rtl";
  setLocale: (l: Locale) => void;
  toggleLocale: () => void;
  t: (key: string) => string;
}

const I18nContext = createContext<I18nContextValue | null>(null);

export function I18nProvider({ children }: { children: React.ReactNode }) {
  const [locale, setLocaleState] = useState<Locale>("en");

  useEffect(() => {
    const saved = window.localStorage.getItem("sc_locale");
    if (saved === "ar" || saved === "en") {
      setLocaleState(saved);
    }
  }, []);

  useEffect(() => {
    const dir = locale === "ar" ? "rtl" : "ltr";
    document.documentElement.lang = locale;
    document.documentElement.dir = dir;
    window.localStorage.setItem("sc_locale", locale);
  }, [locale]);

  const value = useMemo<I18nContextValue>(
    () => ({
      locale,
      dir: locale === "ar" ? "rtl" : "ltr",
      setLocale: setLocaleState,
      toggleLocale: () => setLocaleState((prev) => (prev === "en" ? "ar" : "en")),
      t: (key: string) => DICTIONARY[locale][key] ?? DICTIONARY.en[key] ?? key,
    }),
    [locale],
  );

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18nContextValue {
  const ctx = useContext(I18nContext);
  if (!ctx) throw new Error("useI18n must be used within I18nProvider");
  return ctx;
}

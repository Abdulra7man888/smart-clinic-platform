import { ApiClientError } from "./api-client";

export type RecoveryActionKind = "login" | "retry" | "slots" | "breakGlass" | "consent";

export interface HumanizedError {
  title: string;
  detail: string;
  nextStep: string;
  actionLabel: string;
  recoveryAction: RecoveryActionKind;
  variant: "error" | "conflict" | "offline";
}

const TECHNICAL_PATTERNS =
  /missing bearer|jwt|sql|postgres|foreign key|uuid|syntax error|econnrefused|failed to fetch|networkerror|unexpected token|internal server/i;

/**
 * Translates raw HTTP / RFC 7807 / network failures into plain, empathetic
 * user-facing language with a concrete next-step recovery action (EN & AR).
 */
export function humanizeApiError(err: unknown, locale: "en" | "ar" = "en"): HumanizedError {
  const ar = locale === "ar";

  if (err instanceof ApiClientError) {
    const { status, code, detail, retry_after_seconds, break_glass_eligible, field_errors } = err.problem;
    const upperCode = (code || "").toUpperCase();

    if (status === 401) {
      return {
        title: ar ? "انتهت جلستك" : "Your session has ended",
        detail: ar
          ? "لأمان حسابك، يرجى تسجيل الدخول مرة أخرى للمتابعة."
          : "For your security, please sign in again to continue.",
        nextStep: ar ? "اضغط على تسجيل الدخول لإعادة فتح الجلسة." : "Tap Sign In to restore your session.",
        actionLabel: ar ? "تسجيل الدخول" : "Sign In",
        recoveryAction: "login",
        variant: "error",
      };
    }

    if (status === 403) {
      if (upperCode.includes("CONSENT")) {
        return {
          title: ar ? "يلزم تأكيد الموافقة أولاً" : "Consent required before continuing",
          detail: ar
            ? "يرجى مراجعة والموافقة على سياسة الخصوصية والموافقة الطبية قبل المتابعة."
            : "Please review and accept the required clinic consent before proceeding.",
          nextStep: ar ? "افتح صفحة الموافقة للتأكيد." : "Open the consent screen to accept.",
          actionLabel: ar ? "مراجعة الموافقة" : "Review Consent",
          recoveryAction: "consent",
          variant: "error",
        };
      }
      if (break_glass_eligible) {
        return {
          title: ar ? "لا تملك صلاحية مباشرة لهذا الملف" : "Direct access not permitted",
          detail: ar
            ? "هذا الملف محمي. في الحالات الطارئة يمكنك طلب وصول طارئ مسجل لمدة ٦٠ دقيقة."
            : "This patient chart is restricted. In a clinical emergency you may request audited 60-minute emergency access.",
          nextStep: ar ? "اطلب الوصول الطارئ مع توثيق السبب الطبي." : "Request emergency access with clinical justification.",
          actionLabel: ar ? "طلب وصول طارئ" : "Request Emergency Access",
          recoveryAction: "breakGlass",
          variant: "error",
        };
      }
      return {
        title: ar ? "ليست لديك صلاحية لهذا الإجراء" : "You don't have permission for this action",
        detail: ar
          ? "تحقق من أنك في الفرع الصحيح أو تواصل مع مدير العيادة لتحديث صلاحياتك."
          : "Check that you are in the right clinic branch, or contact your clinic admin if you need access.",
        nextStep: ar ? "حاول التبديل للفرع الصحيح أو العودة للرئيسية." : "Switch clinic branch or return to your workspace.",
        actionLabel: ar ? "إعادة المحاولة" : "Retry",
        recoveryAction: "retry",
        variant: "error",
      };
    }

    if (status === 409) {
      return {
        title: ar ? "تم تحديث هذا الموعد أو السجل للتو" : "This time slot or record just changed",
        detail: ar
          ? "قام مستخدم آخر بحجز هذا الوقت أو تعديل السجل قبلك بلحظات."
          : "Another user booked this time slot or saved an update just before you.",
        nextStep: ar ? "قم بالتحديث واختر وقتًا أو خيارًا آخر." : "Refresh and pick another available time.",
        actionLabel: ar ? "اختيار وقت آخر" : "Choose Another Time",
        recoveryAction: "slots",
        variant: "conflict",
      };
    }

    if (status === 422 || status === 400) {
      if (upperCode.includes("HOLD_EXPIRED")) {
        return {
          title: ar ? "انتهت مهلة حجز الموعد" : "Your time-slot hold expired",
          detail: ar
            ? "تم تحرير الوقت المحدد لعدم إتمام التأكيد خلال المهلة."
            : "The held slot was released before checkout completed.",
          nextStep: ar ? "اختر موعدًا متاحًا مرة أخرى لإتمام الحجز." : "Pick an available slot again to complete booking.",
          actionLabel: ar ? "اختيار موعد جديد" : "Pick Another Slot",
          recoveryAction: "slots",
          variant: "conflict",
        };
      }
      const firstField = field_errors?.[0];
      const readableDetail =
        firstField?.message ||
        (detail && !TECHNICAL_PATTERNS.test(detail)
          ? detail
          : ar
            ? "يرجى مراجعة الحقول المدخلة والتأكد من اكتمالها بشكل صحيح."
            : "Please review the highlighted fields and correct any invalid entries.");
      return {
        title: ar ? "تحقق من البيانات المدخلة" : "Please check your details",
        detail: readableDetail,
        nextStep: ar ? "صحّح البيانات وحاول الحفظ مجددًا." : "Update the form fields and try again.",
        actionLabel: ar ? "حاول مجددًا" : "Try Again",
        recoveryAction: "retry",
        variant: "error",
      };
    }

    if (status === 429) {
      const wait = retry_after_seconds ?? 30;
      return {
        title: ar ? "محاولات كثيرة جدًا" : "Too many requests right now",
        detail: ar
          ? `يرجى الانتظار ${wait} ثانية قبل المحاولة مرة أخرى.`
          : `Please wait ${wait} seconds before trying again.`,
        nextStep: ar ? "انتظر قليلًا ثم اضغط إعادة المحاولة." : "Wait a moment, then tap Retry.",
        actionLabel: ar ? "إعادة المحاولة" : "Retry",
        recoveryAction: "retry",
        variant: "error",
      };
    }

    if (status === 404) {
      return {
        title: ar ? "لم يتم العثور على السجل" : "We couldn't find that record",
        detail: ar
          ? "قد يكون هذا الموعد أو السجل قد نُقل أو أُلغي."
          : "This appointment or record may have been removed or cancelled.",
        nextStep: ar ? "قم بتحديث القائمة للتحقق من أحدث البيانات." : "Refresh the page to load the latest list.",
        actionLabel: ar ? "تحديث" : "Refresh",
        recoveryAction: "retry",
        variant: "error",
      };
    }

    if (status === 410) {
      return {
        title: ar ? "انتهت صلاحية هذا الرابط أو الجلسة" : "This link or session has expired",
        detail:
          detail && !TECHNICAL_PATTERNS.test(detail)
            ? detail
            : ar
              ? "انتهت صلاحية رابط الدعوة أو تم إنهاء جلسة الاستشارة بالفعل."
              : "This invite link has expired or the consultation session has already ended.",
        nextStep: ar
          ? "اطلب من الطبيب إرسال رابط دعوة جديد إذا كانت الجلسة لا تزال نشطة."
          : "Ask the clinician for a new invite link if the consultation is still active.",
        actionLabel: ar ? "العودة" : "Go Back",
        recoveryAction: "retry",
        variant: "error",
      };
    }

    if (status >= 500) {
      return {
        title: ar ? "تعذّر إتمام الطلب مؤقتًا" : "Clinic service temporarily unavailable",
        detail: ar
          ? "واجه الخادم مشكلة مؤقتة. لم تُفقد بياناتك."
          : "Our clinic server hit a temporary hiccup. Your data is safe.",
        nextStep: ar ? "انتظر بضع ثوانٍ ثم اضغط إعادة المحاولة." : "Wait a few seconds and tap Retry.",
        actionLabel: ar ? "إعادة المحاولة" : "Retry",
        recoveryAction: "retry",
        variant: "error",
      };
    }

    if (detail && !TECHNICAL_PATTERNS.test(detail)) {
      return {
        title: ar ? "تعذّر تنفيذ الإجراء" : "Could not complete action",
        detail,
        nextStep: ar ? "يرجى المحاولة مرة أخرى." : "Please try again.",
        actionLabel: ar ? "إعادة المحاولة" : "Retry",
        recoveryAction: "retry",
        variant: "error",
      };
    }
  }

  const rawMsg = err instanceof Error ? err.message : "";
  if (/failed to fetch|network|offline|load failed/i.test(rawMsg)) {
    return {
      title: ar ? "تعذّر الاتصال بالإنترنت" : "Unable to reach the clinic server",
      detail: ar
        ? "يبدو أن الاتصال بالإنترنت متوقف أو غير مستقر حاليًا."
        : "Your internet connection appears offline or unstable right now.",
      nextStep: ar ? "تحقق من الاتصال ثم اضغط إعادة المحاولة." : "Check your connection and tap Retry.",
      actionLabel: ar ? "إعادة المحاولة" : "Retry",
      recoveryAction: "retry",
      variant: "offline",
    };
  }

  return {
    title: ar ? "حدث خطأ غير متوقع" : "Something went wrong",
    detail:
      rawMsg && !TECHNICAL_PATTERNS.test(rawMsg)
        ? rawMsg
        : ar
          ? "لم نتمكن من إتمام طلبك الآن. يرجى المحاولة مرة أخرى."
          : "We couldn't complete your request right now. Please try again.",
    nextStep: ar ? "اضغط إعادة المحاولة أو حدّث الصفحة." : "Tap Retry or refresh the page.",
    actionLabel: ar ? "إعادة المحاولة" : "Retry",
    recoveryAction: "retry",
    variant: "error",
  };
}

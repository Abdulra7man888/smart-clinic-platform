export interface ProblemDetails {
  type?: string;
  title?: string;
  status: number;
  code: string;
  detail: string;
  request_id?: string;
  field_errors?: Array<{ field: string; code: string; message: string }>;
  break_glass_eligible?: boolean;
  target_patient_id?: string | null;
  retry_after_seconds?: number;
  pending_templates?: ConsentTemplateDto[];
  conflict_type?: string;
  suggested_slots?: Array<Record<string, unknown>>;
  waitlist_eligible?: boolean;
  current_etag?: string;
}

export interface UserProfileDto {
  id: string;
  email: string | null;
  phone: string | null;
  sso_provider: string;
  role: "Patient" | "Doctor" | "Nurse" | "Receptionist" | "BillingSpecialist" | "Admin";
  full_name: string;
  full_name_ar: string | null;
  avatar_url: string | null;
  preferred_locale: "en" | "ar";
  preferred_timezone: string;
  theme_preference: "System" | "Light" | "Dark";
  notification_preferences: Record<string, boolean>;
  mfa_enabled: boolean;
  account_status: string;
  last_login_at: string | null;
  is_platform_admin?: boolean;
  clinic_ids?: string[];
  patient_id?: string | null;
  doctor_id?: string | null;
}

export interface AuthTokenResponseDto {
  mfa_required: boolean;
  mfa_challenge_token: string | null;
  access_token: string | null;
  refresh_token: string | null;
  expires_in_seconds: number | null;
  user: UserProfileDto | null;
}

export interface ConsentTemplateDto {
  id: string;
  clinic_id: string | null;
  consent_type: string;
  version: string;
  title: string;
  title_ar: string;
  body_markdown: string;
  body_markdown_ar: string;
  document_hash: string;
  is_active: boolean;
  is_mandatory: boolean;
  effective_from: string;
}

export interface ConsentRecordDto {
  id: string;
  clinic_id: string | null;
  patient_id: string;
  signed_by_user_id: string;
  consent_template_id: string | null;
  consent_type: string;
  policy_version: string;
  accepted: boolean;
  signed_at: string;
  revoked_at: string | null;
  document_hash: string;
}

export interface UserSessionDto {
  id: string;
  device_name: string | null;
  device_os: string | null;
  device_type: string | null;
  ip_address: string | null;
  last_active_at: string;
  expires_at: string;
  revoked_at: string | null;
  is_current: boolean;
}

export interface BreakGlassEventDto {
  id: string;
  clinic_id: string;
  clinician_user_id: string;
  patient_id: string;
  audit_log_id: string;
  audit_log_created_at: string;
  clinical_justification: string;
  granted_at: string;
  expires_at: string;
  revoked_early_at: string | null;
  admin_review_status: string;
  access_scope: "ReadOnlyEHR";
}

export class ApiClientError extends Error {
  public readonly problem: ProblemDetails;
  constructor(problem: ProblemDetails) {
    super(problem.detail || problem.code || "API error");
    this.problem = problem;
  }
}

export interface ApiHeadersContext {
  accessToken: string | null;
  locale: "en" | "ar";
  clinicId?: string | null;
  patientProfileId?: string | null;
  breakGlassId?: string | null;
  ifMatch?: string | null;
  idempotencyKey?: string | null;
}

export const PUBLIC_API_BASE_URL =
  process.env.NEXT_PUBLIC_API_BASE_URL || "http://localhost:8080/api/v1";

export async function apiRequest<T>(
  path: string,
  options: {
    method?: "GET" | "POST" | "PATCH" | "PUT" | "DELETE";
    body?: unknown;
    ctx: ApiHeadersContext;
    onTokenRefreshed?: (resp: AuthTokenResponseDto) => void;
    retried?: boolean;
  },
): Promise<{ data: T; etag: string | null; breakGlassExpiresAt: string | null }> {
  const headers: Record<string, string> = {
    "Accept-Language": options.ctx.locale,
  };
  if (options.body !== undefined) {
    headers["Content-Type"] = "application/json";
  }
  if (options.ctx.accessToken) {
    headers["Authorization"] = `Bearer ${options.ctx.accessToken}`;
  }
  if (options.ctx.clinicId) {
    headers["X-Clinic-Id"] = options.ctx.clinicId;
  }
  if (options.ctx.patientProfileId) {
    headers["X-Patient-Profile-Id"] = options.ctx.patientProfileId;
  }
  if (options.ctx.breakGlassId) {
    headers["X-Break-Glass-Id"] = options.ctx.breakGlassId;
  }
  if (options.ctx.ifMatch) {
    headers["If-Match"] = options.ctx.ifMatch;
  }
  if (options.ctx.idempotencyKey) {
    headers["Idempotency-Key"] = options.ctx.idempotencyKey;
  }

  const res = await fetch(`${PUBLIC_API_BASE_URL}${path}`, {
    method: options.method ?? "GET",
    headers,
    body: options.body !== undefined ? JSON.stringify(options.body) : undefined,
    cache: "no-store",
  });

  // Transparent single-retry refresh via HttpOnly Next.js BFF cookie on 401
  if (res.status === 401 && !options.retried && options.ctx.accessToken && options.onTokenRefreshed) {
    const refreshRes = await fetch("/api/session/refresh", {
      method: "POST",
      headers: { "Accept-Language": options.ctx.locale },
    });
    if (refreshRes.ok) {
      const refreshed = (await refreshRes.json()) as AuthTokenResponseDto;
      if (refreshed.access_token) {
        options.onTokenRefreshed(refreshed);
        return apiRequest<T>(path, {
          ...options,
          ctx: { ...options.ctx, accessToken: refreshed.access_token },
          retried: true,
        });
      }
    }
  }

  if (res.status === 204) {
    return {
      data: undefined as T,
      etag: res.headers.get("etag"),
      breakGlassExpiresAt: res.headers.get("x-break-glass-expires-at"),
    };
  }

  const rawText = await res.text();
  const parsed = rawText ? JSON.parse(rawText) : null;
  if (!res.ok) {
    const problem: ProblemDetails =
      parsed && typeof parsed === "object"
        ? {
            status: res.status,
            code: parsed.code || "API_ERROR",
            detail: parsed.detail || res.statusText,
            ...parsed,
          }
        : {
            status: res.status,
            code: "API_ERROR",
            detail: res.statusText || "Request failed",
          };
    throw new ApiClientError(problem);
  }

  return {
    data: parsed as T,
    etag: res.headers.get("etag"),
    breakGlassExpiresAt: res.headers.get("x-break-glass-expires-at"),
  };
}

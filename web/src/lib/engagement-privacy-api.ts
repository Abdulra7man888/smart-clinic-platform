export interface NotificationDto {
  id: string;
  clinic_id: string | null;
  user_id: string;
  channel: "InApp" | "Email" | "SMS" | "Push" | "WhatsApp";
  category: string;
  priority: "Normal" | "High" | "Urgent";
  title: string;
  title_ar: string | null;
  body: string;
  body_ar: string | null;
  deep_link_path: string | null;
  reference_entity_type: string | null;
  reference_entity_id: string | null;
  delivery_status: "Queued" | "Sent" | "Delivered" | "Failed" | "Read";
  sent_at: string | null;
  read_at: string | null;
  created_at: string;
}

export interface NotificationListResponseDto {
  unread_count: number;
  data: NotificationDto[];
  meta: {
    limit: number;
    has_more: boolean;
    next_cursor: string | null;
  };
}

export interface ReviewDto {
  id: string;
  encounter_id: string;
  doctor_id: string;
  rating: number;
  comment: string | null;
  is_anonymous: boolean;
  is_published: boolean;
  patient_display_name: string | null;
  created_at: string;
}

export interface AiTranscriptDto {
  id: string;
  video_session_id: string;
  language_detected: string | null;
  draft_soap_json: {
    subjective?: string;
    objective?: string;
    assessment?: string;
    plan?: string;
    [key: string]: unknown;
  } | null;
  status: "Transcribing" | "DraftReady" | "AppliedToNote" | "Discarded" | "Failed";
  model_version: string | null;
}

export interface PrivacyRequestDto {
  id: string;
  user_id: string;
  patient_id: string | null;
  request_type: "DataExport" | "RightToErasure";
  status: "Requested" | "Verifying" | "Processing" | "Completed" | "PartiallyRetained" | "Rejected";
  export_expires_at: string | null;
  statutory_retention_note: string | null;
  requested_at: string;
  completed_at: string | null;
}

export interface PrivacyRequestListResponseDto {
  data: PrivacyRequestDto[];
}

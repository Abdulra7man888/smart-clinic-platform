import type { AppointmentDto } from "@/features/scheduling";
import type { TriageIntakeDto } from "@/features/ehr-clinical";

export type WaitingRoomStatus =
  | "Waiting"
  | "TriageInProgress"
  | "DeviceIssue"
  | "ReadyForDoctor"
  | "Admitted"
  | "LeftQueue"
  | "NoShow";

export interface WaitingRoomEntryDto {
  id: string;
  clinic_id: string;
  branch_id: string;
  appointment_id: string;
  patient_id: string;
  doctor_id: string;
  status: WaitingRoomStatus;
  queue_position: number | null;
  estimated_wait_minutes: number | null;
  device_check_passed: boolean;
  device_check_details: Record<string, unknown>;
  triage_ready_at: string | null;
  joined_at: string;
  admitted_at: string | null;
}

export interface PatientSummaryDto {
  id: string;
  mrn: string;
  first_name: string;
  last_name: string;
  full_name_ar: string | null;
  date_of_birth: string;
  biological_sex: string;
  guardian_patient_id: string | null;
  guardian_relationship: string;
}

export interface WaitingRoomQueueItemDto {
  entry: WaitingRoomEntryDto;
  patient: PatientSummaryDto;
  appointment: AppointmentDto;
  triage: TriageIntakeDto | null;
}

export interface EncounterDetailDto {
  id: string;
  clinic_id: string;
  branch_id: string;
  patient_id: string;
  doctor_id: string;
  appointment_id: string | null;
  async_consultation_id: string | null;
  encounter_number: string;
  encounter_type: "LiveVideo" | "AudioOnly" | "InPerson" | "AsyncEVisit";
  status: "Open" | "Finalized" | "Cancelled";
  started_at: string;
  ended_at: string | null;
  follow_up_chat_expires_at: string | null;
  follow_up_message_limit: number;
  triage: TriageIntakeDto | null;
}

export interface VideoSessionDto {
  id: string;
  clinic_id: string;
  appointment_id: string;
  livekit_room_name: string;
  status:
    | "Initializing"
    | "Active"
    | "Reconnecting"
    | "AudioOnlyFallback"
    | "Ended"
    | "AbortedTechFail";
  recording_enabled: boolean;
  patient_recording_consent_id: string | null;
  doctor_recording_consent_id: string | null;
  ai_scribe_enabled: boolean;
  started_at: string | null;
  ended_at: string | null;
  duration_seconds: number | null;
  abort_reason: string | null;
}

export interface LiveKitJoinCredentialsDto {
  video_session_id: string;
  livekit_url: string;
  livekit_room_name: string;
  livekit_token: string;
  guest_ws_token: string | null;
  token_expires_at: string;
  participant_id: string;
}

export interface AdmissionResponseDto {
  appointment: AppointmentDto;
  encounter: EncounterDetailDto;
  video_session: VideoSessionDto | null;
  livekit: LiveKitJoinCredentialsDto | null;
}

export type ParticipantRole = "Patient" | "Doctor" | "Specialist" | "Interpreter" | "Caregiver";
export type ConnectionMode = "Video" | "AudioOnly";
export type RecordingConsentType = "SessionRecording" | "AIScribe";
export type AbortResolutionPolicy = "AutoRefund" | "PriorityReschedule";

export interface SessionParticipantDto {
  id: string;
  video_session_id: string;
  user_id: string | null;
  participant_role: ParticipantRole;
  display_name: string;
  livekit_identity: string;
  connection_mode: ConnectionMode;
  joined_at: string | null;
  left_at: string | null;
}

export interface InviteParticipantResponseDto {
  participant: SessionParticipantDto;
  invite_url: string;
  expires_at: string;
}

export interface ChatMessageDto {
  id: string;
  video_session_id: string;
  sender_user_id: string | null;
  sender_participant_id: string | null;
  message_type: "Text" | "File" | "System";
  body: string | null;
  attachment_filename: string | null;
  attachment_mime_type: string | null;
  attachment_size_bytes: number | null;
  attachment_download_url: string | null;
  sent_at: string;
}

export interface GuestInviteInfoDto {
  video_session_id: string;
  participant_role: ParticipantRole;
  clinic_name: string;
  doctor_display_name: string;
  privacy_notice_markdown: string;
  privacy_notice_markdown_ar?: string;
  expires_at: string;
}

export function participantRoleLabel(role: ParticipantRole, locale: "en" | "ar"): string {
  const map: Record<ParticipantRole, [string, string]> = {
    Patient: ["Patient", "المريض"],
    Doctor: ["Doctor", "الطبيب"],
    Specialist: ["Consulting Specialist", "طبيب استشاري مشارك"],
    Interpreter: ["Medical Interpreter", "مترجم طبي"],
    Caregiver: ["Family Caregiver", "مرافق عائلي"],
  };
  const pair = map[role] ?? [role, role];
  return locale === "ar" ? pair[1] : pair[0];
}

export function videoSessionStatusLabel(
  status: VideoSessionDto["status"],
  locale: "en" | "ar",
): string {
  const map: Record<VideoSessionDto["status"], [string, string]> = {
    Initializing: ["Connecting", "جارٍ الاتصال"],
    Active: ["Live · Encrypted HD", "مباشر · مشفّر HD"],
    Reconnecting: ["Reconnecting", "إعادة الاتصال"],
    AudioOnlyFallback: ["Live · Audio-Only", "مباشر · صوت فقط"],
    Ended: ["Call Ended", "انتهت الجلسة"],
    AbortedTechFail: ["Ended (Connection Issue)", "أُنهيت بسبب عطل تقني"],
  };
  const pair = map[status] ?? [status, status];
  return locale === "ar" ? pair[1] : pair[0];
}

export function formatPatientDisplayName(
  patient: PatientSummaryDto,
  locale: "en" | "ar",
): string {
  if (locale === "ar" && patient.full_name_ar?.trim()) {
    return patient.full_name_ar.trim();
  }
  return `${patient.first_name} ${patient.last_name}`.trim();
}

export function formatWaitingDuration(joinedAt: string, locale: "en" | "ar"): string {
  const mins = Math.max(0, Math.round((Date.now() - new Date(joinedAt).getTime()) / 60_000));
  if (locale === "ar") {
    return mins < 1 ? "الآن" : `${mins} د`;
  }
  return mins < 1 ? "<1m" : `${mins}m`;
}

export function waitingRoomStatusLabel(status: WaitingRoomStatus, locale: "en" | "ar"): string {
  const map: Record<WaitingRoomStatus, [string, string]> = {
    Waiting: ["Waiting", "في الانتظار"],
    TriageInProgress: ["Nurse Review", "قيد الفرز"],
    DeviceIssue: ["Device Check Needed", "مشكلة في الجهاز"],
    ReadyForDoctor: ["Ready for Doctor", "جاهز للطبيب"],
    Admitted: ["In Visit", "تم الإدخال"],
    LeftQueue: ["Left Queue", "غادر القائمة"],
    NoShow: ["No-Show", "لم يحضر"],
  };
  const pair = map[status] ?? [status, status];
  return locale === "ar" ? pair[1] : pair[0];
}

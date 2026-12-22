//! Canonical Post-Commit WebSocket Event Publishers (`api/asyncapi.yaml` v1.1.1).
//! Keeps domain services concise and guarantees payload shapes match AsyncAPI contracts 1:1.

use chrono::{DateTime, Utc};
use clinic_domain::consultations_media::realtime::{event_types, WsChannel, WsEventEnvelope};
use clinic_domain::scheduling::models::{AppointmentView, WaitingRoomEntryView, WaitlistEntryView};
use clinic_infra::realtime_broker::RealtimeBroker;
use serde_json::json;
use uuid::Uuid;

pub async fn publish_queue_updated(
    broker: &RealtimeBroker,
    entry: &WaitingRoomEntryView,
    correlation_id: Option<Uuid>,
) {
    let ev = WsEventEnvelope::new(
        WsChannel::WaitingRoom {
            appointment_id: entry.appointment_id,
        },
        event_types::WAITING_ROOM_QUEUE_UPDATED,
        correlation_id,
        json!({
            "waiting_room_entry_id": entry.id,
            "appointment_id": entry.appointment_id,
            "status": entry.status,
            "queue_position": entry.queue_position,
            "estimated_wait_minutes": entry.estimated_wait_minutes,
        }),
    );
    broker.publish(ev).await;
}

pub async fn publish_triage_readiness_updated(
    broker: &RealtimeBroker,
    entry: &WaitingRoomEntryView,
    urgent_flag: bool,
    ai_intake_summary_ready: bool,
    correlation_id: Option<Uuid>,
) {
    let payload = json!({
        "waiting_room_entry_id": entry.id,
        "appointment_id": entry.appointment_id,
        "status": entry.status,
        "triage_ready_at": entry.triage_ready_at.map(|t| t.to_rfc3339()),
        "urgent_flag": urgent_flag,
        "ai_intake_summary_ready": ai_intake_summary_ready,
    });

    for ch in [
        WsChannel::WaitingRoom {
            appointment_id: entry.appointment_id,
        },
        WsChannel::DoctorQueue {
            doctor_id: entry.doctor_id,
        },
        WsChannel::BranchTriageBoard {
            branch_id: entry.branch_id,
        },
    ] {
        broker
            .publish(WsEventEnvelope::new(
                ch,
                event_types::WAITING_ROOM_TRIAGE_READINESS_UPDATED,
                correlation_id,
                payload.clone(),
            ))
            .await;
    }
}

pub async fn publish_triage_board_card_updated(
    broker: &RealtimeBroker,
    entry: &WaitingRoomEntryView,
    previous_status: &str,
    urgent_flag: bool,
    correlation_id: Option<Uuid>,
) {
    let ev = WsEventEnvelope::new(
        WsChannel::BranchTriageBoard {
            branch_id: entry.branch_id,
        },
        event_types::TRIAGE_BOARD_CARD_UPDATED,
        correlation_id,
        json!({
            "waiting_room_entry_id": entry.id,
            "appointment_id": entry.appointment_id,
            "previous_status": previous_status,
            "new_status": entry.status,
            "urgent_flag": urgent_flag,
        }),
    );
    broker.publish(ev).await;
}

#[allow(clippy::too_many_arguments)]
pub async fn publish_patient_admitted(
    broker: &RealtimeBroker,
    appointment_id: Uuid,
    encounter_id: Uuid,
    video_session_id: Option<Uuid>,
    visit_type: &str,
    room_number: Option<&str>,
    admitted_at: DateTime<Utc>,
    correlation_id: Option<Uuid>,
) {
    let ev = WsEventEnvelope::new(
        WsChannel::WaitingRoom { appointment_id },
        event_types::WAITING_ROOM_PATIENT_ADMITTED,
        correlation_id,
        json!({
            "appointment_id": appointment_id,
            "encounter_id": encounter_id,
            "video_session_id": video_session_id,
            "visit_type": visit_type,
            "room_number": room_number,
            "admitted_at": admitted_at.to_rfc3339(),
        }),
    );
    broker.publish(ev).await;
}

pub async fn publish_entry_closed(
    broker: &RealtimeBroker,
    appointment_id: Uuid,
    final_status: &str,
    reason: Option<&str>,
    correlation_id: Option<Uuid>,
) {
    let ev = WsEventEnvelope::new(
        WsChannel::WaitingRoom { appointment_id },
        event_types::WAITING_ROOM_ENTRY_CLOSED,
        correlation_id,
        json!({
            "appointment_id": appointment_id,
            "final_status": final_status,
            "reason": reason,
        }),
    );
    broker.publish(ev).await;
}

pub async fn publish_doctor_queue_checked_in(
    broker: &RealtimeBroker,
    entry: &WaitingRoomEntryView,
    visit_type: &str,
    symptom_severity: Option<&str>,
    correlation_id: Option<Uuid>,
) {
    let ev = WsEventEnvelope::new(
        WsChannel::DoctorQueue {
            doctor_id: entry.doctor_id,
        },
        event_types::DOCTOR_QUEUE_PATIENT_CHECKED_IN,
        correlation_id,
        json!({
            "waiting_room_entry_id": entry.id,
            "appointment_id": entry.appointment_id,
            "patient_id": entry.patient_id,
            "visit_type": visit_type,
            "device_check_passed": entry.device_check_passed,
            "symptom_severity": symptom_severity,
        }),
    );
    broker.publish(ev).await;
}

pub async fn publish_doctor_queue_reordered(
    broker: &RealtimeBroker,
    doctor_id: Uuid,
    remaining_entries: &[WaitingRoomEntryView],
    correlation_id: Option<Uuid>,
) {
    let ordered_ids: Vec<Uuid> = remaining_entries.iter().map(|e| e.appointment_id).collect();
    let ev = WsEventEnvelope::new(
        WsChannel::DoctorQueue { doctor_id },
        event_types::DOCTOR_QUEUE_REORDERED,
        correlation_id,
        json!({ "ordered_appointment_ids": ordered_ids }),
    );
    broker.publish(ev).await;

    for entry in remaining_entries {
        publish_queue_updated(broker, entry, correlation_id).await;
    }
}

pub async fn publish_room_status_changed(
    broker: &RealtimeBroker,
    branch_id: Uuid,
    room_id: Uuid,
    room_number: &str,
    operational_status: &str,
    current_appointment_id: Option<Uuid>,
    correlation_id: Option<Uuid>,
) {
    let ev = WsEventEnvelope::new(
        WsChannel::BranchRoomBoard { branch_id },
        event_types::ROOM_BOARD_ROOM_STATUS_CHANGED,
        correlation_id,
        json!({
            "room_id": room_id,
            "room_number": room_number,
            "operational_status": operational_status,
            "current_appointment_id": current_appointment_id,
        }),
    );
    broker.publish(ev).await;
}

pub async fn publish_appointment_room_updated(
    broker: &RealtimeBroker,
    appt: &AppointmentView,
    action: &str,
    correlation_id: Option<Uuid>,
) {
    let ev = WsEventEnvelope::new(
        WsChannel::BranchRoomBoard {
            branch_id: appt.branch_id,
        },
        event_types::ROOM_BOARD_APPOINTMENT_UPDATED,
        correlation_id,
        json!({
            "appointment_id": appt.id,
            "room_id": appt.room_id,
            "action": action,
        }),
    );
    broker.publish(ev).await;
}

pub async fn publish_waitlist_updated(
    broker: &RealtimeBroker,
    entry: &WaitlistEntryView,
    correlation_id: Option<Uuid>,
) {
    let ev = WsEventEnvelope::new(
        WsChannel::BranchRoomBoard {
            branch_id: entry.branch_id,
        },
        event_types::WAITLIST_UPDATED,
        correlation_id,
        json!({
            "waitlist_entry_id": entry.id,
            "doctor_id": entry.doctor_id,
            "status": entry.status.as_pg_str(),
            "offered_slot_start_at": entry.offered_slot_start_at.map(|t| t.to_rfc3339()),
        }),
    );
    broker.publish(ev).await;
}

/// Composite post-commit publisher for appointment check-in across all 4 interested channels.
pub async fn on_appointment_checked_in(
    broker: &RealtimeBroker,
    appt: &AppointmentView,
    entry: &WaitingRoomEntryView,
    symptom_severity: Option<&str>,
    urgent_flag: bool,
    correlation_id: Option<Uuid>,
) {
    publish_queue_updated(broker, entry, correlation_id).await;
    publish_doctor_queue_checked_in(
        broker,
        entry,
        appt.visit_type.as_pg_str(),
        symptom_severity,
        correlation_id,
    )
    .await;
    publish_triage_board_card_updated(broker, entry, "Scheduled", urgent_flag, correlation_id)
        .await;
    publish_appointment_room_updated(broker, appt, "CheckedIn", correlation_id).await;
}

/// Composite post-commit publisher for physical room assignment or check-out.
pub async fn on_room_transition(
    broker: &RealtimeBroker,
    appt: &AppointmentView,
    room_id: Option<Uuid>,
    room_number: Option<&str>,
    action: &str,
    new_room_status: &str,
    correlation_id: Option<Uuid>,
) {
    publish_appointment_room_updated(broker, appt, action, correlation_id).await;
    let current_appt_id = (action == "RoomAssigned").then_some(appt.id);
    if let (Some(rid), Some(rn)) = (room_id, room_number) {
        publish_room_status_changed(
            broker,
            appt.branch_id,
            rid,
            rn,
            new_room_status,
            current_appt_id,
            correlation_id,
        )
        .await;
    }
}

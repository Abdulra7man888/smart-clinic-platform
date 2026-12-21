//! DST-Safe Interval Sweep-Line Slot Engine (`SCR-012`, `SCR-045`).
//!
//! Complexity: O((T + O + B) log(T + O + B) + S) time, O(T + O + B + S) space
//!   - Templates are pre-bucketed by `day_of_week` (`[Vec<&TemplateRule>; 7]`, O(T) build, O(1) lookup).
//!   - Overrides are pre-indexed by `override_date` (`HashMap<NaiveDate, Vec<&OverrideRule>>`, O(O) build, O(1) lookup).
//!   - Blocked intervals (negative overrides + active appointments) are sorted & merged in O((O + B) log(O + B)).
//!   - Open windows are swept with a monotonic two-pointer scan emitting S discrete bookable slots.
//!   - DST spring-forward gaps resolve via binary search over `[1, 180]` minutes (<= 8 steps).

use crate::scheduling::fsm::VisitType;
use crate::scheduling::models::AvailableSlotView;
use crate::shared::error::DomainError;
use chrono::{
    DateTime, Datelike, Duration, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc,
};
use chrono_tz::Tz;
use std::collections::HashMap;
use std::str::FromStr;
use uuid::Uuid;

pub const MAX_SLOT_QUERY_DAYS: i64 = 31;
const DEFAULT_SLOT_DURATION_MINUTES: i16 = 20;
const DEFAULT_BUFFER_MINUTES: i16 = 5;

#[derive(Debug, Clone)]
pub struct TemplateRule {
    pub branch_id: Uuid,
    pub day_of_week: i16, // 0=Sunday .. 6=Saturday
    pub start_time_local: NaiveTime,
    pub end_time_local: NaiveTime,
    pub slot_duration_minutes: i16,
    pub buffer_minutes: i16,
    pub allowed_visit_types: Vec<VisitType>,
    pub is_active: bool,
    pub effective_from: NaiveDate,
    pub effective_until: Option<NaiveDate>,
}

#[derive(Debug, Clone)]
pub struct OverrideRule {
    pub branch_id: Option<Uuid>,
    pub override_date: NaiveDate,
    pub start_time_local: Option<NaiveTime>,
    pub end_time_local: Option<NaiveTime>,
    pub is_available: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusyInterval {
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct SlotComputeInput<'a> {
    pub branch_id: Uuid,
    pub branch_timezone: &'a str,
    pub visit_type: VisitType,
    pub date_from: NaiveDate,
    pub date_to: NaiveDate,
    pub now_utc: DateTime<Utc>,
    pub templates: &'a [TemplateRule],
    pub overrides: &'a [OverrideRule],
    pub busy_intervals: &'a [BusyInterval],
}

#[derive(Debug, Clone)]
struct OpenWindow {
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    slot_duration: Duration,
    buffer_duration: Duration,
    visit_types: Vec<VisitType>,
}

/// Computes all bookable UTC slots in `[date_from, date_to]` for a doctor at a branch.
pub fn compute_available_slots(
    input: &SlotComputeInput<'_>,
) -> Result<Vec<AvailableSlotView>, DomainError> {
    if input.date_to < input.date_from {
        return Err(DomainError::validation_field(
            "date_to",
            "INVALID_DATE_RANGE",
            "date_to must be on or after date_from",
        ));
    }
    let span_days = (input.date_to - input.date_from).num_days() + 1;
    if span_days > MAX_SLOT_QUERY_DAYS {
        return Err(DomainError::validation_field(
            "date_to",
            "DATE_RANGE_TOO_LARGE",
            format!("Slot lookup range cannot exceed {MAX_SLOT_QUERY_DAYS} days"),
        ));
    }

    let tz = Tz::from_str(input.branch_timezone).map_err(|_| {
        DomainError::validation_field(
            "branch_timezone",
            "INVALID_TIMEZONE",
            format!("Unsupported IANA timezone: {}", input.branch_timezone),
        )
    })?;

    // Pre-bucket templates by weekday (O(T)) and overrides by date (O(O)) for O(1) per-day lookup.
    let mut templates_by_dow: [Vec<&TemplateRule>; 7] = Default::default();
    let mut default_dur = (DEFAULT_SLOT_DURATION_MINUTES, DEFAULT_BUFFER_MINUTES);
    let mut found_default = false;
    for tmpl in input.templates {
        if !tmpl.is_active || tmpl.branch_id != input.branch_id {
            continue;
        }
        if !found_default {
            default_dur = (tmpl.slot_duration_minutes, tmpl.buffer_minutes);
            found_default = true;
        }
        if (0..=6).contains(&tmpl.day_of_week)
            && tmpl.allowed_visit_types.contains(&input.visit_type)
        {
            templates_by_dow[tmpl.day_of_week as usize].push(tmpl);
        }
    }

    let mut overrides_by_date: HashMap<NaiveDate, Vec<&OverrideRule>> = HashMap::new();
    for ov in input.overrides {
        if ov.branch_id.is_none() || ov.branch_id == Some(input.branch_id) {
            overrides_by_date
                .entry(ov.override_date)
                .or_default()
                .push(ov);
        }
    }

    let mut open_windows: Vec<OpenWindow> = Vec::new();
    let mut blocked: Vec<BusyInterval> = input
        .busy_intervals
        .iter()
        .copied()
        .filter(|b| b.end_at > b.start_at)
        .collect();

    let mut cur_date = input.date_from;
    while cur_date <= input.date_to {
        let dow = cur_date.weekday().num_days_from_sunday() as usize;
        for tmpl in &templates_by_dow[dow] {
            if cur_date < tmpl.effective_from || tmpl.effective_until.is_some_and(|u| cur_date > u)
            {
                continue;
            }
            let start_at = local_to_utc_dst_safe(tz, cur_date, tmpl.start_time_local, false);
            let end_at = local_to_utc_dst_safe(tz, cur_date, tmpl.end_time_local, true);
            if end_at > start_at {
                open_windows.push(OpenWindow {
                    start_at,
                    end_at,
                    slot_duration: Duration::minutes(i64::from(tmpl.slot_duration_minutes)),
                    buffer_duration: Duration::minutes(i64::from(tmpl.buffer_minutes)),
                    visit_types: tmpl.allowed_visit_types.clone(),
                });
            }
        }

        if let Some(day_overrides) = overrides_by_date.get(&cur_date) {
            for ov in day_overrides {
                apply_override_for_day(
                    tz,
                    cur_date,
                    ov,
                    default_dur,
                    &mut open_windows,
                    &mut blocked,
                );
            }
        }
        cur_date += Duration::days(1);
    }

    if open_windows.is_empty() {
        return Ok(Vec::new());
    }

    let merged_blocked = merge_intervals(blocked);
    open_windows.sort_by_key(|w| w.start_at);
    Ok(sweep_and_dedup_slots(
        &open_windows,
        &merged_blocked,
        input.now_utc,
    ))
}

fn apply_override_for_day(
    tz: Tz,
    cur_date: NaiveDate,
    ov: &OverrideRule,
    default_dur: (i16, i16),
    open_windows: &mut Vec<OpenWindow>,
    blocked: &mut Vec<BusyInterval>,
) {
    if ov.is_available {
        let (s_local, e_local) = match (ov.start_time_local, ov.end_time_local) {
            (Some(s), Some(e)) => (s, e),
            _ => (
                NaiveTime::from_hms_opt(9, 0, 0).unwrap_or_default(),
                NaiveTime::from_hms_opt(17, 0, 0).unwrap_or_default(),
            ),
        };
        let start_at = local_to_utc_dst_safe(tz, cur_date, s_local, false);
        let end_at = local_to_utc_dst_safe(tz, cur_date, e_local, true);
        if end_at > start_at {
            open_windows.push(OpenWindow {
                start_at,
                end_at,
                slot_duration: Duration::minutes(i64::from(default_dur.0)),
                buffer_duration: Duration::minutes(i64::from(default_dur.1)),
                visit_types: vec![VisitType::Video, VisitType::AudioOnly, VisitType::InPerson],
            });
        }
    } else {
        let (start_at, end_at) = match (ov.start_time_local, ov.end_time_local) {
            (Some(s), Some(e)) => (
                local_to_utc_dst_safe(tz, cur_date, s, false),
                local_to_utc_dst_safe(tz, cur_date, e, true),
            ),
            _ => {
                let midnight = NaiveTime::from_hms_opt(0, 0, 0).unwrap_or_default();
                (
                    local_to_utc_dst_safe(tz, cur_date, midnight, false),
                    local_to_utc_dst_safe(tz, cur_date + Duration::days(1), midnight, false),
                )
            }
        };
        if end_at > start_at {
            blocked.push(BusyInterval { start_at, end_at });
        }
    }
}

fn sweep_and_dedup_slots(
    open_windows: &[OpenWindow],
    merged_blocked: &[BusyInterval],
    now_utc: DateTime<Utc>,
) -> Vec<AvailableSlotView> {
    let mut raw_slots: Vec<AvailableSlotView> = Vec::new();
    let mut base_block_idx: usize = 0;

    for win in open_windows {
        while base_block_idx < merged_blocked.len()
            && merged_blocked[base_block_idx].end_at <= win.start_at
        {
            base_block_idx += 1;
        }
        let mut b_idx = base_block_idx;
        let mut cursor = win.start_at;

        while cursor + win.slot_duration <= win.end_at {
            let slot_end = cursor + win.slot_duration;
            let buffer_end = slot_end + win.buffer_duration;

            while b_idx < merged_blocked.len() && merged_blocked[b_idx].end_at <= cursor {
                b_idx += 1;
            }
            if b_idx < merged_blocked.len() && merged_blocked[b_idx].start_at < buffer_end {
                cursor = merged_blocked[b_idx].end_at;
                continue;
            }
            if cursor >= now_utc {
                raw_slots.push(AvailableSlotView {
                    start_at: cursor,
                    end_at: slot_end,
                    buffer_end_at: buffer_end,
                    visit_types: win.visit_types.clone(),
                });
            }
            cursor = buffer_end;
        }
    }

    raw_slots.sort_by_key(|s| (s.start_at, s.end_at, s.buffer_end_at));
    let mut deduped: Vec<AvailableSlotView> = Vec::with_capacity(raw_slots.len());
    for slot in raw_slots {
        if let Some(last) = deduped.last_mut() {
            if last.start_at == slot.start_at
                && last.end_at == slot.end_at
                && last.buffer_end_at == slot.buffer_end_at
            {
                for vt in slot.visit_types {
                    if !last.visit_types.contains(&vt) {
                        last.visit_types.push(vt);
                    }
                }
                continue;
            }
        }
        deduped.push(slot);
    }
    deduped
}

/// Resolves `(slot_duration_minutes, buffer_minutes)` for a booking timestamp.
pub fn resolve_slot_durations_for_booking(
    templates: &[TemplateRule],
    branch_id: Uuid,
    branch_timezone: &str,
    scheduled_start_at: DateTime<Utc>,
    visit_type: VisitType,
) -> (i16, i16) {
    let tz = Tz::from_str(branch_timezone).unwrap_or(chrono_tz::Asia::Riyadh);
    let local_dt = scheduled_start_at.with_timezone(&tz);
    let local_date = local_dt.date_naive();
    let local_time = local_dt.time();
    let dow = local_date.weekday().num_days_from_sunday() as i16;

    if let Some(t) = templates.iter().find(|t| {
        t.is_active
            && t.branch_id == branch_id
            && t.day_of_week == dow
            && local_date >= t.effective_from
            && t.effective_until.is_none_or(|u| local_date <= u)
            && t.allowed_visit_types.contains(&visit_type)
            && local_time >= t.start_time_local
            && local_time < t.end_time_local
    }) {
        return (t.slot_duration_minutes, t.buffer_minutes);
    }

    templates
        .iter()
        .find(|t| t.is_active && t.branch_id == branch_id)
        .map(|t| (t.slot_duration_minutes, t.buffer_minutes))
        .unwrap_or((DEFAULT_SLOT_DURATION_MINUTES, DEFAULT_BUFFER_MINUTES))
}

fn merge_intervals(mut intervals: Vec<BusyInterval>) -> Vec<BusyInterval> {
    if intervals.is_empty() {
        return intervals;
    }
    intervals.sort_by_key(|i| (i.start_at, i.end_at));
    let mut merged: Vec<BusyInterval> = Vec::with_capacity(intervals.len());
    for interval in intervals {
        if let Some(last) = merged.last_mut() {
            if interval.start_at <= last.end_at {
                if interval.end_at > last.end_at {
                    last.end_at = interval.end_at;
                }
                continue;
            }
        }
        merged.push(interval);
    }
    merged
}

/// Converts branch-local `(date, time)` to UTC safely across DST gaps and folds.
/// Uses binary search over `[1, 180]` minutes (`O(log 180) <= 8` probes) on spring-forward gaps.
fn local_to_utc_dst_safe(
    tz: Tz,
    date: NaiveDate,
    time: NaiveTime,
    prefer_latest: bool,
) -> DateTime<Utc> {
    let naive = NaiveDateTime::new(date, time);
    match tz.from_local_datetime(&naive) {
        LocalResult::Single(dt) => dt.with_timezone(&Utc),
        LocalResult::Ambiguous(earliest, latest) => {
            if prefer_latest {
                latest.with_timezone(&Utc)
            } else {
                earliest.with_timezone(&Utc)
            }
        }
        LocalResult::None => {
            let (mut lo, mut hi) = (1i64, 180i64);
            while lo < hi {
                let mid = lo + (hi - lo) / 2;
                let probe = naive + Duration::minutes(mid);
                if matches!(tz.from_local_datetime(&probe), LocalResult::None) {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
            let resolved = naive + Duration::minutes(lo);
            match tz.from_local_datetime(&resolved) {
                LocalResult::Single(dt) => dt.with_timezone(&Utc),
                LocalResult::Ambiguous(earliest, _) => earliest.with_timezone(&Utc),
                LocalResult::None => DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }
    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }
    fn tmpl(
        branch_id: Uuid,
        dow: i16,
        s: NaiveTime,
        e: NaiveTime,
        dur: i16,
        buf: i16,
    ) -> TemplateRule {
        TemplateRule {
            branch_id,
            day_of_week: dow,
            start_time_local: s,
            end_time_local: e,
            slot_duration_minutes: dur,
            buffer_minutes: buf,
            allowed_visit_types: vec![VisitType::Video, VisitType::InPerson],
            is_active: true,
            effective_from: d(2026, 1, 1),
            effective_until: None,
        }
    }

    #[test]
    fn generates_discrete_slots_with_buffer_in_riyadh_timezone() {
        let bid = Uuid::now_v7();
        let templates = [tmpl(bid, 0, t(9, 0), t(10, 30), 20, 10)];
        let slots = compute_available_slots(&SlotComputeInput {
            branch_id: bid,
            branch_timezone: "Asia/Riyadh",
            visit_type: VisitType::Video,
            date_from: d(2026, 6, 14),
            date_to: d(2026, 6, 14),
            now_utc: Utc.with_ymd_and_hms(2026, 6, 14, 0, 0, 0).unwrap(),
            templates: &templates,
            overrides: &[],
            busy_intervals: &[],
        })
        .unwrap();
        assert_eq!(slots.len(), 3);
        assert_eq!(
            slots[0].start_at,
            Utc.with_ymd_and_hms(2026, 6, 14, 6, 0, 0).unwrap()
        );
        assert_eq!(
            slots[0].buffer_end_at,
            Utc.with_ymd_and_hms(2026, 6, 14, 6, 30, 0).unwrap()
        );
    }

    #[test]
    fn subtracts_busy_appointments_and_respects_buffer_overlap() {
        let bid = Uuid::now_v7();
        let templates = [tmpl(bid, 0, t(9, 0), t(11, 0), 30, 5)];
        let busy = [BusyInterval {
            start_at: Utc.with_ymd_and_hms(2026, 6, 14, 6, 30, 0).unwrap(),
            end_at: Utc.with_ymd_and_hms(2026, 6, 14, 7, 5, 0).unwrap(),
        }];
        let slots = compute_available_slots(&SlotComputeInput {
            branch_id: bid,
            branch_timezone: "Asia/Riyadh",
            visit_type: VisitType::Video,
            date_from: d(2026, 6, 14),
            date_to: d(2026, 6, 14),
            now_utc: Utc.with_ymd_and_hms(2026, 6, 14, 0, 0, 0).unwrap(),
            templates: &templates,
            overrides: &[],
            busy_intervals: &busy,
        })
        .unwrap();
        assert_eq!(slots.len(), 1);
        assert_eq!(
            slots[0].start_at,
            Utc.with_ymd_and_hms(2026, 6, 14, 7, 5, 0).unwrap()
        );
    }

    #[test]
    fn handles_full_day_holiday_partial_block_and_extra_shift_overrides() {
        let bid = Uuid::now_v7();
        let templates = [
            tmpl(bid, 0, t(9, 0), t(11, 0), 30, 0),
            tmpl(bid, 1, t(9, 0), t(11, 0), 30, 0),
        ];
        let overrides = [
            OverrideRule {
                branch_id: None,
                override_date: d(2026, 6, 14),
                start_time_local: None,
                end_time_local: None,
                is_available: false,
            },
            OverrideRule {
                branch_id: Some(bid),
                override_date: d(2026, 6, 15),
                start_time_local: Some(t(9, 30)),
                end_time_local: Some(t(10, 30)),
                is_available: false,
            },
            OverrideRule {
                branch_id: Some(bid),
                override_date: d(2026, 6, 16),
                start_time_local: Some(t(14, 0)),
                end_time_local: Some(t(15, 0)),
                is_available: true,
            },
        ];
        let slots = compute_available_slots(&SlotComputeInput {
            branch_id: bid,
            branch_timezone: "UTC",
            visit_type: VisitType::Video,
            date_from: d(2026, 6, 14),
            date_to: d(2026, 6, 16),
            now_utc: Utc.with_ymd_and_hms(2026, 6, 13, 0, 0, 0).unwrap(),
            templates: &templates,
            overrides: &overrides,
            busy_intervals: &[],
        })
        .unwrap();
        assert_eq!(slots.len(), 4);
        assert_eq!(
            slots[0].start_at,
            Utc.with_ymd_and_hms(2026, 6, 15, 9, 0, 0).unwrap()
        );
        assert_eq!(
            slots[3].start_at,
            Utc.with_ymd_and_hms(2026, 6, 16, 14, 30, 0).unwrap()
        );
    }

    #[test]
    fn handles_dst_spring_forward_gap_and_fall_back_fold_safely() {
        let bid = Uuid::now_v7();
        let templates = [tmpl(bid, 0, t(1, 0), t(4, 0), 60, 0)];
        let spring = compute_available_slots(&SlotComputeInput {
            branch_id: bid,
            branch_timezone: "America/New_York",
            visit_type: VisitType::Video,
            date_from: d(2026, 3, 8),
            date_to: d(2026, 3, 8),
            now_utc: Utc.with_ymd_and_hms(2026, 3, 1, 0, 0, 0).unwrap(),
            templates: &templates,
            overrides: &[],
            busy_intervals: &[],
        })
        .unwrap();
        assert_eq!(spring.len(), 2);

        // Template starting inside the spring-forward gap (02:30 -> resolves cleanly to 03:00 EDT = 07:00Z)
        let gap_tmpl = [tmpl(bid, 0, t(2, 30), t(4, 0), 60, 0)];
        let gap_slots = compute_available_slots(&SlotComputeInput {
            branch_id: bid,
            branch_timezone: "America/New_York",
            visit_type: VisitType::Video,
            date_from: d(2026, 3, 8),
            date_to: d(2026, 3, 8),
            now_utc: Utc.with_ymd_and_hms(2026, 3, 1, 0, 0, 0).unwrap(),
            templates: &gap_tmpl,
            overrides: &[],
            busy_intervals: &[],
        })
        .unwrap();
        assert_eq!(gap_slots.len(), 1);
        assert_eq!(
            gap_slots[0].start_at,
            Utc.with_ymd_and_hms(2026, 3, 8, 7, 0, 0).unwrap()
        );

        let fall = compute_available_slots(&SlotComputeInput {
            branch_id: bid,
            branch_timezone: "America/New_York",
            visit_type: VisitType::Video,
            date_from: d(2026, 11, 1),
            date_to: d(2026, 11, 1),
            now_utc: Utc.with_ymd_and_hms(2026, 10, 1, 0, 0, 0).unwrap(),
            templates: &templates,
            overrides: &[],
            busy_intervals: &[],
        })
        .unwrap();
        assert_eq!(fall.len(), 4);
    }

    #[test]
    fn filters_past_slots_and_rejects_excessive_date_range() {
        let bid = Uuid::now_v7();
        let templates = [tmpl(bid, 0, t(9, 0), t(11, 0), 30, 0)];
        let slots = compute_available_slots(&SlotComputeInput {
            branch_id: bid,
            branch_timezone: "UTC",
            visit_type: VisitType::Video,
            date_from: d(2026, 6, 14),
            date_to: d(2026, 6, 14),
            now_utc: Utc.with_ymd_and_hms(2026, 6, 14, 9, 45, 0).unwrap(),
            templates: &templates,
            overrides: &[],
            busy_intervals: &[],
        })
        .unwrap();
        assert_eq!(slots.len(), 2);
        assert!(compute_available_slots(&SlotComputeInput {
            branch_id: bid,
            branch_timezone: "UTC",
            visit_type: VisitType::Video,
            date_from: d(2026, 6, 1),
            date_to: d(2026, 7, 15),
            now_utc: Utc.with_ymd_and_hms(2026, 6, 1, 0, 0, 0).unwrap(),
            templates: &templates,
            overrides: &[],
            busy_intervals: &[],
        })
        .is_err());
    }
}

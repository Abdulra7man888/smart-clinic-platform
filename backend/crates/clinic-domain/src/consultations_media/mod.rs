//! Bounded Context 3: Consultations & Media (6 tables)
//! Owns writes to: waiting_room_entries, video_sessions, session_participants, chat_messages,
//! async_consultations, follow_up_messages.

pub mod async_visits;
pub mod follow_up;
pub mod realtime;
pub mod video;
pub mod waiting_room;

//! Vues des chambres et lits de l'hôpital.

use chrono::NaiveDate;
use serde::Serialize;
use utoipa::ToSchema;

use crate::models::hospital::{HospitalBed, HospitalBedReason, RoomWithBeds};

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct HospitalBedOut {
    pub id: i32,
    pub room_id: i32,
    pub label: String,
    pub is_place: bool,
    pub is_consultation: bool,
    pub color: Option<String>,
    pub patient_name: Option<String>,
    pub assigned_by: Option<String>,
    pub accident: String,
    pub arrival_date: Option<NaiveDate>,
    pub care_done: bool,
    /// `none`, `to_notify` ou `notified`.
    pub police_status: String,
    pub reason: String,
}

impl From<&HospitalBed> for HospitalBedOut {
    fn from(b: &HospitalBed) -> Self {
        Self {
            id: b.id,
            room_id: b.room_id,
            label: b.label.clone(),
            is_place: b.is_place,
            is_consultation: b.is_consultation,
            color: b.color.clone(),
            patient_name: b.patient_name.clone(),
            assigned_by: b.assigned_by.clone(),
            accident: b.accident.clone(),
            arrival_date: b.arrival_date,
            care_done: b.care_done,
            police_status: b.police_status.clone(),
            reason: b.reason.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct HospitalRoomOut {
    pub id: i32,
    pub name: String,
    pub is_place: bool,
    pub is_consultation: bool,
    pub color: Option<String>,
    pub beds: Vec<HospitalBedOut>,
}

impl From<&RoomWithBeds> for HospitalRoomOut {
    fn from(r: &RoomWithBeds) -> Self {
        Self {
            id: r.room.id,
            name: r.room.name.clone(),
            is_place: r.room.is_place,
            is_consultation: r.room.is_consultation,
            color: r.room.color.clone(),
            beds: r.beds.iter().map(HospitalBedOut::from).collect(),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct HospitalBedReasonOut {
    pub id: i32,
    pub name: String,
    pub color: Option<String>,
}

impl From<&HospitalBedReason> for HospitalBedReasonOut {
    fn from(r: &HospitalBedReason) -> Self {
        Self {
            id: r.id,
            name: r.name.clone(),
            color: r.color.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct HospitalRoomsOut {
    pub rooms: Vec<HospitalRoomOut>,
    pub reasons: Vec<HospitalBedReasonOut>,
    pub can_manage: bool,
}

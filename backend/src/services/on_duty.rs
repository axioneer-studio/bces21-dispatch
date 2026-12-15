//! Personnes en service et où : tout le monde placé sur le Dispatch, sauf
//! « Hors service BCES » (agents dans aucune case).

use std::collections::{HashMap, HashSet};

use crate::errors::AppResult;
use crate::models::dispatch::{DispatchState, SlotWithAssignments};
use crate::models::employee::Employee;
use crate::models::intervention_status::InterventionStatus;
use crate::services::dispatch_settings::read_card_order;
use crate::services::hospital_places::consultation_rooms;
use crate::state::AppState;
use crate::views::on_duty::{OnDutyGroup, OnDutyOut, OnDutyPerson, OnDutyServices};

/// Cases fixes, dans l'ordre du Dispatch ; les interventions suivent la Centrale.
const FIXED: [(&str, &str); 6] = [
    ("hopital", "Hôpital"),
    ("astreinte", "Astreinte"),
    ("conges", "Congés"),
    ("ipt", "IPT"),
    ("astreinte-fin", "Astreinte fin de service"),
    ("pause", "Pause"),
];

fn card_title(category: &str) -> Option<&'static str> {
    match category {
        "status" => Some("Inter."),
        "consultation" => Some("Consult."),
        "appointment" => Some("RDV."),
        "training" => Some("Forma."),
        _ => None,
    }
}

fn person(employee: &Employee) -> OnDutyPerson {
    OnDutyPerson {
        name: format!("{} {}", employee.first_name, employee.last_name).trim().to_owned(),
        grade: employee.grade.as_ref().map(|g| g.name.clone()),
        grade_color: employee.grade.as_ref().map(|g| g.color.clone()),
        is_temporary: employee.is_temporary,
    }
}

/// Grade (le plus haut d'abord ; sans grade en dernier), date d'arrivée (la
/// plus ancienne d'abord), puis ordre alphabétique.
pub fn sort_people(employees: &mut [&Employee]) {
    employees.sort_by_key(|e| {
        (
            e.grade.as_ref().map_or(i64::MAX, |g| i64::from(g.level)),
            e.arrival_date.is_none(),
            e.arrival_date,
            e.first_name.to_lowercase(),
            e.last_name.to_lowercase(),
        )
    });
}

pub async fn on_duty(state: &AppState) -> AppResult<OnDutyOut> {
    let slots = {
        let mut conn = state.db.acquire().await?;
        SlotWithAssignments::all(&mut conn).await?
    };
    let employee_ids: Vec<i32> =
        slots.iter().flat_map(|s| s.assignments.iter().map(|a| a.employee_id)).collect();
    let employees: HashMap<i32, Employee> = Employee::by_ids(&state.db, &employee_ids)
        .await?
        .into_iter()
        .map(|e| (e.id, e))
        .collect();
    let statuses: HashMap<String, InterventionStatus> =
        InterventionStatus::all(&state.db)
            .await?
            .into_iter()
            .map(|s| (s.key.clone(), s))
            .collect();
    let card_order = read_card_order(&state.db).await?;
    let room_labels: HashMap<String, String> = consultation_rooms(&state.db)
        .await?
        .into_iter()
        .map(|r| (r.key, r.label))
        .collect();

    let people = |slot: &SlotWithAssignments| -> Vec<&Employee> {
        let mut assignments: Vec<_> = slot.assignments.iter().collect();
        assignments.sort_by_key(|a| a.order);
        assignments
            .iter()
            .filter_map(|a| employees.get(&a.employee_id))
            .filter(|e| e.is_active)
            .collect()
    };
    let category = |slot: &SlotWithAssignments| -> String {
        let kind = slot
            .slot
            .status
            .as_ref()
            .and_then(|s| statuses.get(s))
            .map_or("status", |s| s.kind.as_str());
        if card_title(kind).is_some() {
            kind.to_owned()
        } else {
            "status".to_owned()
        }
    };
    let status_detail = |slot: &SlotWithAssignments| -> Option<String> {
        let status = slot
            .slot
            .status
            .as_ref()
            .filter(|s| !s.is_empty())
            .and_then(|s| statuses.get(s));
        let mut parts = Vec::new();
        if let Some(status) = status {
            parts.push(format!("{} {}", status.emoji, status.label).trim().to_owned());
        }
        if status.is_some_and(|s| s.kind == "consultation") {
            if let Some(room) = slot
                .slot
                .consultation_room
                .as_ref()
                .filter(|r| !r.is_empty())
                .and_then(|r| room_labels.get(r))
            {
                parts.push(room.clone());
            }
        } else if let Some(zip) = slot.slot.zip_code.as_ref().filter(|z| !z.is_empty()) {
            parts.push(zip.clone());
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    };

    let by_kind: HashMap<&str, &SlotWithAssignments> =
        slots.iter().map(|s| (s.slot.kind.as_str(), s)).collect();
    let mut interventions: Vec<&SlotWithAssignments> = slots
        .iter()
        .filter(|s| matches!(s.slot.kind.as_str(), "intervention" | "consultation"))
        .collect();
    interventions.sort_by_key(|s| {
        let cat = category(s);
        (
            card_order.iter().position(|c| *c == cat).unwrap_or(card_order.len()),
            s.slot.order,
            s.slot.id,
        )
    });

    let mut groups = Vec::new();
    let mut seen = HashSet::new();
    let mut add =
        |kind: &str, label: String, employees: Vec<&Employee>, detail: Option<String>| {
            let mut fresh: Vec<&Employee> =
                employees.into_iter().filter(|e| !seen.contains(&e.id)).collect();
            seen.extend(fresh.iter().map(|e| e.id));
            if !fresh.is_empty() {
                sort_people(&mut fresh);
                groups.push(OnDutyGroup {
                    kind: kind.to_owned(),
                    label,
                    detail,
                    people: fresh.into_iter().map(person).collect(),
                });
            }
        };
    if let Some(centrale) = by_kind.get("centrale") {
        add("centrale", "Centrale".into(), people(centrale), status_detail(centrale));
    }
    let mut counts: HashMap<String, usize> = HashMap::new();
    for slot in interventions {
        let cat = category(slot);
        let count = counts.entry(cat.clone()).or_default();
        *count += 1;
        let label = format!("{} {count}", card_title(&cat).unwrap_or("Inter."));
        add("intervention", label, people(slot), status_detail(slot));
    }
    for (kind, label) in FIXED {
        if let Some(slot) = by_kind.get(kind) {
            add(kind, label.into(), people(slot), None);
        }
    }
    let count = seen.len();
    let dispatch = DispatchState::get(&state.db).await?;
    Ok(OnDutyOut {
        count,
        groups,
        services: OnDutyServices {
            hospital: dispatch.hospital_status,
            lses: dispatch.lses_status,
            lses_central: dispatch.lses_central,
            safd: dispatch.safd_status,
        },
    })
}

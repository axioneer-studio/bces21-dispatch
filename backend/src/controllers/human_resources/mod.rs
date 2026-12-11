//! Ressources humaines : la liste des employés est visible au Dispatch ; le
//! reste est réservé au droit RH (formation qui le donne, ou Direction).

pub mod requests;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use self::requests::{
    EmployeeAccountLinkRequest, EmployeeCreateRequest, EmployeeUpdateRequest, MyTileUpdateRequest,
    ProfileMessageUpdateRequest,
};
use crate::errors::{AppResult, ErrorBody};
use crate::extractors::{Path, ValidJson};
use crate::middleware::auth::{Auth, DispatchPage, HrAccess, ProfileModerator, Require};
use crate::models::employee::EmployeeFields;
use crate::models::grade::Grade;
use crate::models::user::User;
use crate::services::employees::{self, EmployeeChanges};
use crate::state::AppState;
use crate::views::common::MessageResponse;
use crate::views::employee::{
    EmployeeAccountOut, EmployeeOut, EmployeeProfileOut, GradeOption, ProfileMessageOut,
};

/// Employés : actifs pour tous, désactivés et détails RH pour le droit RH.
#[utoipa::path(get, path = "/api/employees", tag = "human resources", security(("session" = [])),
    responses((status = 200, body = Vec<EmployeeOut>), (status = 403, body = ErrorBody)))]
pub async fn list_employees(
    State(state): State<AppState>,
    Require(user, ..): Require<DispatchPage>,
) -> AppResult<Json<Vec<EmployeeOut>>> {
    Ok(Json(employees::list_employees(&state, &user).await?))
}

/// Fenêtre « Détail » d'une tuile.
#[utoipa::path(get, path = "/api/employees/{employee_id}/profile", tag = "human resources", security(("session" = [])),
    params(("employee_id" = i32, Path)), responses((status = 200, body = EmployeeProfileOut), (status = 404, body = ErrorBody)))]
pub async fn employee_profile(
    State(state): State<AppState>,
    Require(user, ..): Require<DispatchPage>,
    Path(employee_id): Path<i32>,
) -> AppResult<Json<EmployeeProfileOut>> {
    Ok(Json(
        employees::employee_profile(&state, employee_id, &user).await?,
    ))
}

/// La tuile revient au prénom (Direction ou super-admin).
#[utoipa::path(delete, path = "/api/employees/{employee_id}/display-name", tag = "human resources", security(("session" = [])),
    params(("employee_id" = i32, Path)), responses((status = 200, body = EmployeeOut), (status = 404, body = ErrorBody)))]
pub async fn revoke_display_name(
    State(state): State<AppState>,
    _: Require<ProfileModerator>,
    Path(employee_id): Path<i32>,
) -> AppResult<Json<EmployeeOut>> {
    let employee = employees::revoke_display_name(&state, employee_id).await?;
    Ok(Json(EmployeeOut::new(&employee, true)))
}

/// La Centrale valide l'astreinte d'un employé.
#[utoipa::path(patch, path = "/api/employees/{employee_id}/astreinte-validate", tag = "human resources",
    security(("session" = [])), params(("employee_id" = i32, Path)),
    responses((status = 200, body = EmployeeOut), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn validate_astreinte(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(employee_id): Path<i32>,
) -> AppResult<Json<EmployeeOut>> {
    let employee = employees::validate_astreinte(&state, employee_id, &user).await?;
    Ok(Json(EmployeeOut::new(&employee, true)))
}

/// Retire l'image de profil du compte lié.
#[utoipa::path(delete, path = "/api/employees/{employee_id}/avatar", tag = "human resources", security(("session" = [])),
    params(("employee_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn revoke_avatar(
    State(state): State<AppState>,
    _: Require<ProfileModerator>,
    Path(employee_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    employees::revoke_avatar(&state, employee_id).await?;
    Ok(Json(MessageResponse::new("Image de profil retirée.")))
}

/// Retire la description du compte lié.
#[utoipa::path(delete, path = "/api/employees/{employee_id}/profile-message", tag = "human resources",
    security(("session" = [])), params(("employee_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn revoke_profile_message(
    State(state): State<AppState>,
    _: Require<ProfileModerator>,
    Path(employee_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    employees::revoke_profile_message(&state, employee_id).await?;
    Ok(Json(MessageResponse::new("Description retirée.")))
}

/// Comptes actifs, pour lier une fiche.
#[utoipa::path(get, path = "/api/employee-accounts", tag = "human resources", security(("session" = [])),
    responses((status = 200, body = Vec<EmployeeAccountOut>), (status = 403, body = ErrorBody)))]
pub async fn list_employee_accounts(
    State(state): State<AppState>,
    _: Require<HrAccess>,
) -> AppResult<Json<Vec<EmployeeAccountOut>>> {
    let users: Vec<User> = User::active_by_rp_name(&state.db).await?;
    Ok(Json(
        users
            .into_iter()
            .map(|u| {
                let name = format!(
                    "{} {}",
                    u.prenom_rp.as_deref().unwrap_or(""),
                    u.nom_rp.as_deref().unwrap_or("")
                )
                .trim()
                .to_owned();
                EmployeeAccountOut {
                    id: u.id,
                    name: if name.is_empty() {
                        u.discord_username.clone()
                    } else {
                        name
                    },
                    discord_username: u.discord_username,
                }
            })
            .collect(),
    ))
}

#[utoipa::path(get, path = "/api/employee-grades", tag = "human resources", security(("session" = [])),
    responses((status = 200, body = Vec<GradeOption>), (status = 403, body = ErrorBody)))]
pub async fn list_employee_grade_options(
    State(state): State<AppState>,
    _: Require<HrAccess>,
) -> AppResult<Json<Vec<GradeOption>>> {
    Ok(Json(
        Grade::all(&state.db)
            .await?
            .iter()
            .map(GradeOption::from)
            .collect(),
    ))
}

#[utoipa::path(post, path = "/api/employees", tag = "human resources", security(("session" = [])),
    request_body = EmployeeCreateRequest,
    responses((status = 201, body = EmployeeOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_employee(
    State(state): State<AppState>,
    _: Require<HrAccess>,
    ValidJson(p): ValidJson<EmployeeCreateRequest>,
) -> AppResult<(StatusCode, Json<EmployeeOut>)> {
    let fields = EmployeeFields {
        first_name: p.first_name,
        last_name: p.last_name,
        display_name: None,
        phone: p.phone,
        email: p.email,
        arrival_date: p.arrival_date.map(|d| d.0),
        gender: p.gender,
        birth_date: p.birth_date.map(|d| d.0),
        diploma: p.diploma,
        boat_license: p.boat_license,
        boat_license_date: p.boat_license_date.map(|d| d.0),
        helicopter_license: p.helicopter_license,
        helicopter_license_date: p.helicopter_license_date.map(|d| d.0),
        competencies: String::new(),
        is_active: true,
        grade_id: p.grade_id,
        account_user_id: p.account_user_id,
    };
    let employee = employees::create_employee(&state, fields, &p.competencies).await?;
    Ok((StatusCode::CREATED, Json(EmployeeOut::new(&employee, true))))
}

#[utoipa::path(patch, path = "/api/employees/{employee_id}", tag = "human resources", security(("session" = [])),
    params(("employee_id" = i32, Path)), request_body = EmployeeUpdateRequest,
    responses((status = 200, body = EmployeeOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn update_employee(
    State(state): State<AppState>,
    _: Require<HrAccess>,
    Path(employee_id): Path<i32>,
    ValidJson(p): ValidJson<EmployeeUpdateRequest>,
) -> AppResult<Json<EmployeeOut>> {
    let changes = EmployeeChanges {
        first_name: p.first_name,
        last_name: p.last_name,
        phone: p.phone,
        email: p.email,
        arrival_date: p.arrival_date.map(|d| d.0),
        gender: p.gender,
        birth_date: p.birth_date.map(|d| d.0),
        diploma: p.diploma,
        boat_license: p.boat_license,
        boat_license_date: p.boat_license_date.map(|d| d.0),
        helicopter_license: p.helicopter_license,
        helicopter_license_date: p.helicopter_license_date.map(|d| d.0),
        competencies: p.competencies,
        is_active: p.is_active,
        grade_id: p.grade_id,
        account_user_id: p.account_user_id,
        display_name: p.display_name,
    };
    let employee = employees::update_employee(&state, employee_id, changes).await?;
    Ok(Json(EmployeeOut::new(&employee, true)))
}

#[utoipa::path(patch, path = "/api/employees/{employee_id}/account", tag = "human resources", security(("session" = [])),
    params(("employee_id" = i32, Path)), request_body = EmployeeAccountLinkRequest,
    responses((status = 200, body = EmployeeOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn link_employee_account(
    State(state): State<AppState>,
    _: Require<HrAccess>,
    Path(employee_id): Path<i32>,
    ValidJson(p): ValidJson<EmployeeAccountLinkRequest>,
) -> AppResult<Json<EmployeeOut>> {
    let employee = employees::link_account(&state, employee_id, p.account_user_id).await?;
    Ok(Json(EmployeeOut::new(&employee, true)))
}

#[utoipa::path(delete, path = "/api/employees/{employee_id}", tag = "human resources", security(("session" = [])),
    params(("employee_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn delete_employee(
    State(state): State<AppState>,
    _: Require<HrAccess>,
    Path(employee_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    employees::delete_employee(&state, employee_id).await?;
    Ok(Json(MessageResponse::new("Employé supprimé.")))
}

/// Tuile active liée au compte connecté (`null` s'il n'en a pas).
#[utoipa::path(get, path = "/api/me/tile", tag = "me", security(("session" = [])),
    responses((status = 200, body = Option<EmployeeOut>), (status = 401, body = ErrorBody)))]
pub async fn my_tile(
    State(state): State<AppState>,
    Auth(user): Auth,
) -> AppResult<Json<Option<EmployeeOut>>> {
    Ok(Json(
        employees::my_tile(&state, user.id())
            .await?
            .map(|e| EmployeeOut::new(&e, false)),
    ))
}

/// Nom affiché sur sa tuile.
#[utoipa::path(patch, path = "/api/me/tile", tag = "me", security(("session" = [])), request_body = MyTileUpdateRequest,
    responses((status = 200, body = EmployeeOut), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn update_my_tile(
    State(state): State<AppState>,
    Auth(user): Auth,
    ValidJson(p): ValidJson<MyTileUpdateRequest>,
) -> AppResult<Json<EmployeeOut>> {
    let employee = employees::update_my_tile(&state, user.id(), p.display_name).await?;
    Ok(Json(EmployeeOut::new(&employee, false)))
}

/// Description du compte, visible dans le détail de sa tuile.
#[utoipa::path(put, path = "/api/me/profile-message", tag = "me", security(("session" = [])),
    request_body = ProfileMessageUpdateRequest, responses((status = 200, body = ProfileMessageOut), (status = 422)))]
pub async fn update_my_profile_message(
    State(state): State<AppState>,
    Auth(user): Auth,
    ValidJson(p): ValidJson<ProfileMessageUpdateRequest>,
) -> AppResult<Json<ProfileMessageOut>> {
    let message = employees::update_my_profile_message(&state, user.id(), p.message).await?;
    Ok(Json(ProfileMessageOut {
        profile_message: message,
    }))
}

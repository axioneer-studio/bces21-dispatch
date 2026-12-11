//! Administration : comptes, rôles, paramètres, Google Sheets et inscriptions.

pub mod requests;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use crate::errors::{AppError, AppResult, ErrorBody};
use crate::extractors::{Form, Path, ValidJson};
use crate::middleware::auth::{Admin, Require, SuperAdmin};
use crate::services::administration::{roles, settings, users};
use crate::state::AppState;
use crate::views::administration::{
    AdminUserOut, AppPermissionOut, ApplicationSettingsOut, BloodSheetConfigOut,
    GoogleSheetsConfigOut, GoogleSheetsTestResponse, RoleLocksOut, RoleOut, StormSettingsOut,
};
use crate::views::common::MessageResponse;
use requests::{
    AdminUserRolesUpdateRequest, AdminUserStatusUpdateRequest, ApplicationSettingsUpdateRequest,
    BloodSheetConfigUpdateRequest, GoogleSheetsConfigUpdateRequest, RoleCreateRequest,
    RoleUpdateRequest, StormSettingsUpdateRequest, SuperAdminUpdateRequest,
};

/// Taille maximale du JSON du compte de service.
const SERVICE_ACCOUNT_MAX_BYTES: usize = 1024 * 1024;

// --- Comptes ---

#[utoipa::path(get, path = "/api/admin/users", tag = "administration", security(("session" = [])),
    responses((status = 200, body = Vec<AdminUserOut>), (status = 403, body = ErrorBody)))]
pub async fn list_users(
    State(state): State<AppState>,
    Require(user, ..): Require<Admin>,
) -> AppResult<Json<Vec<AdminUserOut>>> {
    Ok(Json(users::list_users(&state, &user).await?))
}

/// Remplace les rôles du compte.
#[utoipa::path(put, path = "/api/admin/users/{user_id}/roles", tag = "administration", security(("session" = [])),
    params(("user_id" = i32, Path)), request_body = AdminUserRolesUpdateRequest,
    responses((status = 200, body = AdminUserOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody)))]
pub async fn update_user_roles(
    State(state): State<AppState>,
    Require(user, ..): Require<Admin>,
    Path(user_id): Path<i32>,
    ValidJson(p): ValidJson<AdminUserRolesUpdateRequest>,
) -> AppResult<Json<AdminUserOut>> {
    Ok(Json(
        users::update_user_roles(&state, user_id, &p.role_ids, &user).await?,
    ))
}

#[utoipa::path(patch, path = "/api/admin/users/{user_id}/super-admin", tag = "administration", security(("session" = [])),
    params(("user_id" = i32, Path)), request_body = SuperAdminUpdateRequest,
    responses((status = 200, body = MessageResponse), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody)))]
pub async fn update_super_admin(
    State(state): State<AppState>,
    Require(user, ..): Require<SuperAdmin>,
    Path(user_id): Path<i32>,
    ValidJson(p): ValidJson<SuperAdminUpdateRequest>,
) -> AppResult<Json<MessageResponse>> {
    users::update_super_admin(&state, user_id, p.is_super_admin, &user).await?;
    Ok(Json(MessageResponse::new("Droits super-admin mis à jour.")))
}

#[utoipa::path(patch, path = "/api/admin/users/{user_id}/activation", tag = "administration", security(("session" = [])),
    params(("user_id" = i32, Path)), request_body = AdminUserStatusUpdateRequest,
    responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn set_user_activation(
    State(state): State<AppState>,
    Require(user, ..): Require<Admin>,
    Path(user_id): Path<i32>,
    ValidJson(p): ValidJson<AdminUserStatusUpdateRequest>,
) -> AppResult<Json<MessageResponse>> {
    Ok(Json(MessageResponse::new(
        users::set_user_activation(&state, user_id, p.is_active, &user).await?,
    )))
}

#[utoipa::path(delete, path = "/api/admin/users/{user_id}", tag = "administration", security(("session" = [])),
    params(("user_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
pub async fn delete_user(
    State(state): State<AppState>,
    Require(user, ..): Require<Admin>,
    Path(user_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    users::delete_user(&state, user_id, &user).await?;
    Ok(Json(MessageResponse::new("Compte utilisateur supprimé.")))
}

// --- Rôles ---

#[utoipa::path(get, path = "/api/admin/roles", tag = "administration", security(("session" = [])),
    responses((status = 200, body = Vec<RoleOut>), (status = 403, body = ErrorBody)))]
pub async fn list_roles(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<Vec<RoleOut>>> {
    Ok(Json(roles::list_roles(&state).await?))
}

/// Permissions applicatives proposées dans les rôles.
#[utoipa::path(get, path = "/api/admin/permissions", tag = "administration", security(("session" = [])),
    responses((status = 200, body = Vec<AppPermissionOut>), (status = 403, body = ErrorBody)))]
pub async fn list_app_permissions(_: Require<Admin>) -> Json<Vec<AppPermissionOut>> {
    Json(roles::list_app_permissions())
}

/// Ce que le compte connecté ne peut pas changer.
#[utoipa::path(get, path = "/api/admin/role-locks", tag = "administration", security(("session" = [])),
    responses((status = 200, body = RoleLocksOut), (status = 403, body = ErrorBody)))]
pub async fn role_locks(Require(user, ..): Require<Admin>) -> Json<RoleLocksOut> {
    Json(roles::role_locks(&user))
}

#[utoipa::path(post, path = "/api/admin/roles", tag = "administration", security(("session" = [])),
    request_body = RoleCreateRequest,
    responses((status = 201, body = RoleOut), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422)))]
pub async fn create_role(
    State(state): State<AppState>,
    Require(user, ..): Require<Admin>,
    ValidJson(p): ValidJson<RoleCreateRequest>,
) -> AppResult<(StatusCode, Json<RoleOut>)> {
    let role = roles::create_role(
        &state,
        &p.name,
        &p.pages,
        &p.permissions,
        p.read_only,
        &user,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(role)))
}

#[utoipa::path(patch, path = "/api/admin/roles/{role_id}", tag = "administration", security(("session" = [])),
    params(("role_id" = i32, Path)), request_body = RoleUpdateRequest,
    responses((status = 200, body = RoleOut), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422)))]
pub async fn update_role(
    State(state): State<AppState>,
    Require(user, ..): Require<Admin>,
    Path(role_id): Path<i32>,
    ValidJson(p): ValidJson<RoleUpdateRequest>,
) -> AppResult<Json<RoleOut>> {
    Ok(Json(
        roles::update_role(&state, role_id, p.into(), &user).await?,
    ))
}

#[utoipa::path(delete, path = "/api/admin/roles/{role_id}", tag = "administration", security(("session" = [])),
    params(("role_id" = i32, Path)),
    responses((status = 200, body = MessageResponse), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody)))]
pub async fn delete_role(
    State(state): State<AppState>,
    Require(user, ..): Require<Admin>,
    Path(role_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    roles::delete_role(&state, role_id, &user).await?;
    Ok(Json(MessageResponse::new(
        "Rôle retiré des comptes et supprimé.",
    )))
}

// --- Paramètres ---

#[utoipa::path(get, path = "/api/admin/settings", tag = "administration", security(("session" = [])),
    responses((status = 200, body = ApplicationSettingsOut), (status = 403, body = ErrorBody)))]
pub async fn get_application_settings(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<ApplicationSettingsOut>> {
    Ok(Json(settings::application_settings(&state).await?))
}

#[utoipa::path(put, path = "/api/admin/settings", tag = "administration", security(("session" = [])),
    request_body = ApplicationSettingsUpdateRequest,
    responses((status = 200, body = ApplicationSettingsOut), (status = 422)))]
pub async fn update_application_settings(
    State(state): State<AppState>,
    _: Require<Admin>,
    ValidJson(p): ValidJson<ApplicationSettingsUpdateRequest>,
) -> AppResult<Json<ApplicationSettingsOut>> {
    Ok(Json(
        settings::update_application_settings(&state, p.registration_open, p.alerts()).await?,
    ))
}

/// Tempête automatique du Dispatch.
#[utoipa::path(get, path = "/api/admin/settings/storm", tag = "administration", security(("session" = [])),
    responses((status = 200, body = StormSettingsOut), (status = 403, body = ErrorBody)))]
pub async fn get_storm_settings(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<StormSettingsOut>> {
    Ok(Json(settings::storm_settings(&state).await?))
}

#[utoipa::path(put, path = "/api/admin/settings/storm", tag = "administration", security(("session" = [])),
    request_body = StormSettingsUpdateRequest, responses((status = 200, body = StormSettingsOut), (status = 422)))]
pub async fn update_storm_settings(
    State(state): State<AppState>,
    _: Require<Admin>,
    ValidJson(p): ValidJson<StormSettingsUpdateRequest>,
) -> AppResult<Json<StormSettingsOut>> {
    let at = chrono::NaiveTime::parse_from_str(&p.time, "%H:%M")
        .map_err(|_| AppError::unprocessable("Heure invalide."))?;
    Ok(Json(
        settings::update_storm_settings(&state, p.enabled, at).await?,
    ))
}

// --- Google Sheets ---

/// Configuration Google Sheets (sans données sensibles), avec un test de connexion.
#[utoipa::path(get, path = "/api/admin/settings/google-sheets", tag = "administration", security(("session" = [])),
    responses((status = 200, body = GoogleSheetsConfigOut), (status = 403, body = ErrorBody)))]
pub async fn get_google_sheets_config(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<GoogleSheetsConfigOut>> {
    Ok(Json(settings::sheets_config(&state, true).await?))
}

#[utoipa::path(put, path = "/api/admin/settings/google-sheets", tag = "administration", security(("session" = [])),
    request_body = GoogleSheetsConfigUpdateRequest, responses((status = 200, body = GoogleSheetsConfigOut), (status = 422)))]
pub async fn update_google_sheets_config(
    State(state): State<AppState>,
    _: Require<Admin>,
    ValidJson(p): ValidJson<GoogleSheetsConfigUpdateRequest>,
) -> AppResult<Json<GoogleSheetsConfigOut>> {
    Ok(Json(
        settings::update_sheets_config(&state, p.into()).await?,
    ))
}

/// Envoie le JSON du compte de service Google (champ `file`), chiffré sur S3.
#[utoipa::path(post, path = "/api/admin/settings/google-sheets/service-account", tag = "administration",
    security(("session" = [])), request_body(content_type = "multipart/form-data", description = "Champ `file` : le JSON."),
    responses((status = 200, body = MessageResponse), (status = 413, body = ErrorBody), (status = 422), (status = 500, body = ErrorBody)))]
pub async fn upload_google_service_account(
    State(state): State<AppState>,
    _: Require<Admin>,
    form: Form,
) -> AppResult<Json<MessageResponse>> {
    let file = form.file("file", SERVICE_ACCOUNT_MAX_BYTES).await?;
    if file.data.len() > SERVICE_ACCOUNT_MAX_BYTES {
        return Err(AppError::payload_too_large(
            "Fichier trop volumineux (1 Mo maximum).",
        ));
    }
    settings::upload_service_account(&state, &file.data).await?;
    Ok(Json(MessageResponse::new(
        "Compte de service Google uploadé vers S3 avec succès.",
    )))
}

#[utoipa::path(delete, path = "/api/admin/settings/google-sheets/service-account", tag = "administration",
    security(("session" = [])), responses((status = 200, body = MessageResponse), (status = 500, body = ErrorBody)))]
pub async fn delete_google_service_account(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<MessageResponse>> {
    settings::delete_service_account(&state).await?;
    Ok(Json(MessageResponse::new(
        "Compte de service Google supprimé de S3 avec succès.",
    )))
}

#[utoipa::path(post, path = "/api/admin/settings/google-sheets/test", tag = "administration", security(("session" = [])),
    responses((status = 200, body = GoogleSheetsTestResponse)))]
pub async fn test_google_sheets_connection(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<GoogleSheetsTestResponse>> {
    Ok(Json(settings::test_sheets_connection(&state).await?))
}

/// État de la configuration, sans test de connexion.
#[utoipa::path(get, path = "/api/admin/settings/google-sheets/status", tag = "administration", security(("session" = [])),
    responses((status = 200, body = GoogleSheetsConfigOut)))]
pub async fn get_google_sheets_status(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<GoogleSheetsConfigOut>> {
    Ok(Json(settings::sheets_config(&state, false).await?))
}

// --- Poches de sang → Google Sheets ---

#[utoipa::path(get, path = "/api/admin/settings/blood-sheet", tag = "administration", security(("session" = [])),
    responses((status = 200, body = BloodSheetConfigOut)))]
pub async fn get_blood_sheet_config(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<BloodSheetConfigOut>> {
    Ok(Json(settings::blood_sheet_out(&state).await?))
}

#[utoipa::path(put, path = "/api/admin/settings/blood-sheet", tag = "administration", security(("session" = [])),
    request_body = BloodSheetConfigUpdateRequest,
    responses((status = 200, body = BloodSheetConfigOut), (status = 422, body = ErrorBody)))]
pub async fn update_blood_sheet_config(
    State(state): State<AppState>,
    _: Require<Admin>,
    ValidJson(p): ValidJson<BloodSheetConfigUpdateRequest>,
) -> AppResult<Json<BloodSheetConfigOut>> {
    Ok(Json(settings::update_blood_sheet(&state, p.into()).await?))
}

/// « Envoyer maintenant » : réécrit la feuille, même sans changement.
#[utoipa::path(post, path = "/api/admin/settings/blood-sheet/sync", tag = "administration", security(("session" = [])),
    responses((status = 200, body = BloodSheetConfigOut), (status = 400, body = ErrorBody)))]
pub async fn sync_blood_sheet(
    State(state): State<AppState>,
    _: Require<Admin>,
) -> AppResult<Json<BloodSheetConfigOut>> {
    Ok(Json(settings::sync_blood_sheet(&state).await?))
}

// --- Inscriptions ---

#[utoipa::path(post, path = "/api/admin/registrations/{user_id}/approve", tag = "administration", security(("session" = [])),
    params(("user_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn approve_registration(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(user_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    Ok(Json(MessageResponse::new(
        users::decide_registration(&state, user_id, true).await?,
    )))
}

#[utoipa::path(post, path = "/api/admin/registrations/{user_id}/reject", tag = "administration", security(("session" = [])),
    params(("user_id" = i32, Path)), responses((status = 200, body = MessageResponse), (status = 404, body = ErrorBody)))]
pub async fn reject_registration(
    State(state): State<AppState>,
    _: Require<Admin>,
    Path(user_id): Path<i32>,
) -> AppResult<Json<MessageResponse>> {
    Ok(Json(MessageResponse::new(
        users::decide_registration(&state, user_id, false).await?,
    )))
}

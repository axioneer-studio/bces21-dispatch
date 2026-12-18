//! Authentification et contrôles d'accès, sous forme d'extracteurs Axum.
//!
//! Les extracteurs s'évaluent dans l'ordre des arguments du handler, avant le
//! corps de la requête : comme avant, un compte sans droit reçoit 401/403
//! avant toute erreur de saisie. [`Auth`] met le compte en cache dans la
//! requête : plusieurs contrôles ne le relisent qu'une fois.

use std::future::Future;
use std::marker::PhantomData;
use std::sync::LazyLock;

use axum::extract::FromRequestParts;
use axum::http::Method;
use axum::http::request::Parts;
use axum_extra::extract::CookieJar;
use regex::Regex;

use crate::errors::{AppError, AppResult};
use crate::models::role::Role;
use crate::services::access::CurrentUser;
use crate::services::access::{
    app_permissions, autopsy, grade_permissions, hospital, pages, profile_moderation,
    service_chief, training_rights,
};
use crate::services::session::{SESSION_TOKEN, authenticate_token};
use crate::state::AppState;

/// Seules écritures qui passent le mode spectateur (« Prendre en charge les
/// blessés », vérifiée par chaque route).
static SPECTATOR_WRITES: LazyLock<[(&'static [&'static str], Regex); 3]> =
    LazyLock::new(|| {
        [
            (&["PATCH"], Regex::new(r"^/api/crisis/victims/\d+$").unwrap()),
            (
                &["PUT", "DELETE"],
                Regex::new(r"^/api/hospital/beds/\d+/patient$").unwrap(),
            ),
            (&["PATCH"], Regex::new(r"^/api/hospital/beds/\d+/flags$").unwrap()),
        ]
    });

fn is_read_method(method: &Method) -> bool {
    matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

/// Un spectateur n'écrit rien, sauf connexion, bouton « Superadmin » et les
/// écritures des blessés.
pub fn spectator_may(method: &Method, path: &str) -> bool {
    is_read_method(method)
        || path.starts_with("/api/auth/")
        || path == "/api/me/super-admin"
        || SPECTATOR_WRITES.iter().any(|(methods, pattern)| {
            methods.contains(&method.as_str()) && pattern.is_match(path)
        })
}

/// Jeton de session du cookie, s'il y en a un.
pub fn session_cookie(parts: &Parts, cookie_name: &str) -> Option<String> {
    CookieJar::from_headers(&parts.headers)
        .get(cookie_name)
        .map(|cookie| cookie.value().to_owned())
        .filter(|value| !value.is_empty())
}

/// Charge le compte de la session et applique les règles de `get_current_user`.
pub async fn load_current_user(
    state: &AppState,
    token: &str,
    method: &Method,
    path: &str,
) -> AppResult<CurrentUser> {
    let user = authenticate_token(&state.db, &state.config, token, SESSION_TOKEN).await?;
    if user.status() != "active" {
        let detail = if user.status() == "pending" {
            "Compte en attente de validation."
        } else {
            "Compte désactivé ou accès refusé."
        };
        return Err(AppError::forbidden(detail));
    }
    let roles = Role::for_user(&state.db, user.id).await?;
    let is_service_chief = service_chief::is_service_chief(&state.db, user.id).await?;
    let current = CurrentUser {
        user,
        roles,
        is_service_chief,
    };
    if current.is_spectator() && !spectator_may(method, path) {
        return Err(AppError::forbidden("Compte spectateur : consultation seule."));
    }
    Ok(current)
}

/// Compte connecté (cookie de session), ou celui posé par une clé API
/// (`middleware::api_key`).
#[derive(Clone, Debug)]
pub struct Auth(pub CurrentUser);

impl FromRequestParts<AppState> for Auth {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if let Some(current) = parts.extensions.get::<CurrentUser>() {
            return Ok(Self(current.clone()));
        }
        let token = session_cookie(parts, &state.config.session_cookie_name)
            .ok_or_else(|| AppError::unauthorized("Non authentifié."))?;
        let current =
            load_current_user(state, &token, &parts.method, parts.uri.path()).await?;
        parts.extensions.insert(current.clone());
        Ok(Self(current))
    }
}

/// Règle d'accès vérifiée après l'authentification.
pub trait Rule: Send + Sync + 'static {
    fn check(
        state: &AppState,
        user: &CurrentUser,
    ) -> impl Future<Output = AppResult<()>> + Send;
}

/// Compte connecté qui respecte la règle `R`.
pub struct Require<R: Rule>(pub CurrentUser, pub PhantomData<R>);

impl<R: Rule> Require<R> {
    pub fn user(&self) -> &CurrentUser {
        &self.0
    }
}

impl<R: Rule> FromRequestParts<AppState> for Require<R> {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let Auth(user) = Auth::from_request_parts(parts, state).await?;
        R::check(state, &user).await?;
        Ok(Self(user, PhantomData))
    }
}

fn page_denied() -> AppError {
    AppError::forbidden("Accès à cette page non autorisé.")
}

/// Accès à au moins une des pages.
pub fn require_any_page(user: &CurrentUser, wanted: &[&str]) -> AppResult<()> {
    debug_assert!(wanted.iter().all(|page| pages::is_known_page(page)));
    if wanted.iter().any(|page| pages::user_has_page_access(user, page)) {
        Ok(())
    } else {
        Err(page_denied())
    }
}

macro_rules! page_rule {
    ($(#[$doc:meta])* $name:ident => [$($page:literal),+]) => {
        $(#[$doc])*
        pub struct $name;
        impl Rule for $name {
            async fn check(_state: &AppState, user: &CurrentUser) -> AppResult<()> {
                require_any_page(user, &[$($page),+])
            }
        }
    };
}

page_rule!(/// Page Dispatch.
    DispatchPage => ["dispatch"]);
page_rule!(/// Page Crise.
    CrisisPage => ["crisis"]);
page_rule!(/// Page Hôpital.
    HospitalPage => ["hospital"]);
page_rule!(/// Page Agenda.
    AgendaPage => ["agenda"]);
page_rule!(/// Page Documents.
    DocumentsPage => ["documents"]);
page_rule!(/// Page Stock.
    StockPage => ["stock"]);
page_rule!(/// Page Formation.
    TrainingPage => ["training"]);
page_rule!(/// Page Direction.
    DirectionPage => ["direction"]);
page_rule!(/// Page Administration.
    AdministrationPage => ["administration"]);
page_rule!(/// Page Direction ou Administration.
    DirectionOrAdministrationPage => ["direction", "administration"]);
page_rule!(/// Dispatch ou Hôpital.
    DispatchOrHospitalPage => ["dispatch", "hospital"]);
page_rule!(/// Dispatch, Hôpital ou Crise.
    DispatchHospitalOrCrisisPage => ["dispatch", "hospital", "crisis"]);

/// Droits super-admin actifs.
pub struct SuperAdmin;
impl Rule for SuperAdmin {
    async fn check(_state: &AppState, user: &CurrentUser) -> AppResult<()> {
        if user.has_super_admin_rights() {
            Ok(())
        } else {
            Err(AppError::forbidden("Droits super-admin requis."))
        }
    }
}

/// Donner et retirer le statut super-admin : Direction et super-admins.
pub struct SuperAdminManager;
impl Rule for SuperAdminManager {
    async fn check(_state: &AppState, user: &CurrentUser) -> AppResult<()> {
        if user.is_service_chief || user.has_super_admin_rights() {
            Ok(())
        } else {
            Err(AppError::forbidden("Réservé à la Direction et aux super-admins."))
        }
    }
}

/// Page Administration (« Droits d'administration »).
pub struct Admin;
impl Rule for Admin {
    async fn check(_state: &AppState, user: &CurrentUser) -> AppResult<()> {
        if pages::user_has_page_access(user, "administration") {
            Ok(())
        } else {
            Err(AppError::forbidden("Droits d’administration requis."))
        }
    }
}

/// « Gérer l'hôpital » (rôle) ou Direction.
pub struct HospitalManager;
impl Rule for HospitalManager {
    async fn check(state: &AppState, user: &CurrentUser) -> AppResult<()> {
        if hospital::user_can_manage_hospital(&state.db, user).await? {
            Ok(())
        } else {
            Err(AppError::forbidden(hospital::HOSPITAL_MANAGE_DENIED))
        }
    }
}

/// Logs : « Gérer l'hôpital » (rôle) et super-admins.
pub struct LogsAccess;
impl Rule for LogsAccess {
    async fn check(_state: &AppState, user: &CurrentUser) -> AppResult<()> {
        if app_permissions::user_has_app_permission(
            user,
            app_permissions::MANAGE_HOSPITAL,
        ) {
            Ok(())
        } else {
            Err(AppError::forbidden("Logs réservés au droit « Gérer l’hôpital »."))
        }
    }
}

/// Autopsie : médecins légistes, Direction, EM et super-admins.
pub struct AutopsyAccess;
impl Rule for AutopsyAccess {
    async fn check(state: &AppState, user: &CurrentUser) -> AppResult<()> {
        if autopsy::user_can_autopsy(&state.db, user).await? {
            Ok(())
        } else {
            Err(AppError::forbidden(autopsy::AUTOPSY_DENIED))
        }
    }
}

/// Gestion de la page Formation : Direction, « Gérer l'hôpital » et
/// Responsable du pôle qui donne le droit Formateur.
pub struct FormationManager;
impl Rule for FormationManager {
    async fn check(state: &AppState, user: &CurrentUser) -> AppResult<()> {
        if crate::services::formation::user_manages_formation(&state.db, user).await? {
            Ok(())
        } else {
            Err(AppError::forbidden(crate::services::formation::MANAGER_DENIED))
        }
    }
}

/// Page Ressources humaines (droit RH).
pub struct HrAccess;
impl Rule for HrAccess {
    async fn check(state: &AppState, user: &CurrentUser) -> AppResult<()> {
        if training_rights::user_has_hr_access(&state.db, user).await? {
            Ok(())
        } else {
            Err(page_denied())
        }
    }
}

/// Révocation des surnoms et images de profil.
pub struct ProfileModerator;
impl Rule for ProfileModerator {
    async fn check(state: &AppState, user: &CurrentUser) -> AppResult<()> {
        if profile_moderation::user_can_moderate_profiles(&state.db, user).await? {
            Ok(())
        } else {
            Err(AppError::forbidden(profile_moderation::PROFILE_MODERATOR_DENIED))
        }
    }
}

macro_rules! grade_rule {
    ($(#[$doc:meta])* $name:ident => $permission:expr) => {
        $(#[$doc])*
        pub struct $name;
        impl Rule for $name {
            async fn check(state: &AppState, user: &CurrentUser) -> AppResult<()> {
                if grade_permissions::user_has_grade_permission(&state.db, user, $permission).await? {
                    Ok(())
                } else {
                    Err(AppError::forbidden(grade_permissions::GRADE_PERMISSION_DENIED))
                }
            }
        }
    };
}

grade_rule!(/// Gérer les interventions.
    ManageSlots => grade_permissions::MANAGE_SLOTS);
grade_rule!(/// Déplacer les tuiles.
    ManageAssignments => grade_permissions::MANAGE_ASSIGNMENTS);
grade_rule!(/// Affecter les radios.
    ManageRadios => grade_permissions::MANAGE_RADIOS);
grade_rule!(/// Statut de l'hôpital.
    ManageState => grade_permissions::MANAGE_STATE);
grade_rule!(/// Fréquences radio.
    ManageFrequencies => grade_permissions::MANAGE_FREQUENCIES);
grade_rule!(/// Prise de note centrale.
    ManageNote => grade_permissions::MANAGE_NOTE);
grade_rule!(/// Tuiles temporaires.
    ManageTemporary => grade_permissions::MANAGE_TEMPORARY);
grade_rule!(/// Événements de l'agenda.
    ManageAgenda => grade_permissions::MANAGE_AGENDA);

macro_rules! app_rule {
    ($(#[$doc:meta])* $name:ident => $permission:expr) => {
        $(#[$doc])*
        pub struct $name;
        impl Rule for $name {
            async fn check(_state: &AppState, user: &CurrentUser) -> AppResult<()> {
                if app_permissions::user_has_app_permission(user, $permission) {
                    Ok(())
                } else {
                    Err(AppError::forbidden(app_permissions::APP_PERMISSION_DENIED))
                }
            }
        }
    };
}

app_rule!(/// « Prendre en charge les blessés ».
    AdmitPatients => app_permissions::ADMIT_PATIENTS);

macro_rules! training_rule {
    ($(#[$doc:meta])* $name:ident => $permission:expr) => {
        $(#[$doc])*
        pub struct $name;
        impl Rule for $name {
            async fn check(state: &AppState, user: &CurrentUser) -> AppResult<()> {
                if training_rights::user_has_training_permission(&state.db, user, $permission).await? {
                    Ok(())
                } else {
                    Err(AppError::forbidden(training_rights::denied_message($permission)))
                }
            }
        }
    };
}

training_rule!(/// Droit « Formateur ».
    Trainer => training_rights::TRAINER);
training_rule!(/// Droit « Médecin légiste ».
    Forensic => training_rights::FORENSIC);
training_rule!(/// Droit « Stock ».
    StockManager => training_rights::STOCK);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectator_writes() {
        assert!(spectator_may(&Method::GET, "/api/dispatch/state"));
        assert!(spectator_may(&Method::POST, "/api/auth/logout"));
        assert!(spectator_may(&Method::PATCH, "/api/me/super-admin"));
        assert!(spectator_may(&Method::PATCH, "/api/crisis/victims/12"));
        assert!(spectator_may(&Method::PUT, "/api/hospital/beds/3/patient"));
        assert!(spectator_may(&Method::DELETE, "/api/hospital/beds/3/patient"));
        assert!(spectator_may(&Method::PATCH, "/api/hospital/beds/3/flags"));
        assert!(!spectator_may(&Method::POST, "/api/crisis/victims"));
        assert!(!spectator_may(&Method::PATCH, "/api/hospital/beds/3/patient"));
        assert!(!spectator_may(&Method::DELETE, "/api/crisis/victims/12"));
    }
}

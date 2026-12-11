//! Vues du compte connecté et de l'authentification.

use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use crate::models::user::User;
use crate::utils::time;

/// Compte connecté, avec ses accès calculés.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct UserResponse {
    pub id: i32,
    pub discord_id: String,
    pub discord_username: String,
    pub discord_avatar: Option<String>,
    pub prenom_rp: Option<String>,
    pub nom_rp: Option<String>,
    pub phone: Option<String>,
    pub profile_message: Option<String>,
    pub status: Option<String>,
    pub competencies: Vec<String>,
    #[serde(serialize_with = "time::opt_utc")]
    pub rp_name_deadline: Option<DateTime<Utc>>,
    pub needs_rp_name: bool,
    #[serde(serialize_with = "time::utc")]
    pub created_at: DateTime<Utc>,
    pub role_names: Vec<String>,
    pub is_super_admin: bool,
    pub super_admin_available: bool,
    pub super_admin_enabled: bool,
    pub is_service_chief: bool,
    pub has_tile: bool,
    pub avatar_url: Option<String>,
    pub can_moderate_profiles: bool,
    pub page_access: Vec<String>,
    pub is_spectator: bool,
    pub app_permissions: Vec<String>,
    pub grade_permissions: Vec<String>,
    pub training_permissions: Vec<String>,
}

impl UserResponse {
    /// Champs du compte seul ; les accès sont complétés par le service.
    pub fn base(user: &User) -> Self {
        Self {
            id: user.id,
            discord_id: user.discord_id.clone(),
            discord_username: user.discord_username.clone(),
            discord_avatar: user.discord_avatar.clone(),
            prenom_rp: user.prenom_rp.clone(),
            nom_rp: user.nom_rp.clone(),
            phone: user.phone.clone(),
            profile_message: user.profile_message.clone(),
            status: Some(user.status().to_owned()),
            competencies: user.competency_list(),
            rp_name_deadline: user.rp_name_deadline,
            needs_rp_name: false,
            created_at: user.created_at,
            role_names: Vec::new(),
            is_super_admin: user.is_super_admin,
            super_admin_available: false,
            super_admin_enabled: user.super_admin_enabled,
            is_service_chief: false,
            has_tile: false,
            avatar_url: None,
            can_moderate_profiles: false,
            page_access: Vec::new(),
            is_spectator: false,
            app_permissions: Vec::new(),
            grade_permissions: Vec::new(),
            training_permissions: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct PendingUserItem {
    pub id: i32,
    pub discord_id: String,
    pub discord_username: String,
    pub discord_avatar: Option<String>,
    pub prenom_rp: Option<String>,
    pub nom_rp: Option<String>,
    pub phone: Option<String>,
    #[serde(serialize_with = "time::utc")]
    pub created_at: DateTime<Utc>,
}

impl From<&User> for PendingUserItem {
    fn from(user: &User) -> Self {
        Self {
            id: user.id,
            discord_id: user.discord_id.clone(),
            discord_username: user.discord_username.clone(),
            discord_avatar: user.discord_avatar.clone(),
            prenom_rp: user.prenom_rp.clone(),
            nom_rp: user.nom_rp.clone(),
            phone: user.phone.clone(),
            created_at: user.created_at,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct PendingListResponse {
    pub users: Vec<PendingUserItem>,
    pub count: usize,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DiscordAuthorizeUrl {
    pub authorize_url: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DiscordExchangeResponse {
    pub message: String,
    pub redirect: String,
    pub token: Option<String>,
    pub expires: Option<String>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct WsTicket {
    pub ticket: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AccountStatus {
    pub status: String,
}

/// Image de profil du compte connecté, après envoi ou retrait.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct AvatarOut {
    pub avatar_url: Option<String>,
}

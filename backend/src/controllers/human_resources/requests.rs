//! Corps de requête des ressources humaines et de la tuile du compte.

use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::services::employees::split_tile_name;
use crate::utils::checks::{Checks, Input};
use crate::utils::patch::Patch;
use crate::utils::time::InputDate;

static PHONE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\d\-\+\(\) ]{6,20}$").unwrap());
static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[^@\s]+@[^@\s]+\.[^@\s]+$").unwrap());
static TILE_NAME_FORBIDDEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("[\u{0000}-\u{001f}\u{007f}-\u{009f}\u{202a}-\u{202e}\u{2066}-\u{2069}]")
        .unwrap()
});
static PROFILE_MESSAGE_FORBIDDEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        "[\u{0000}-\u{0009}\u{000b}-\u{001f}\u{007f}-\u{009f}\u{202a}-\u{202e}\u{2066}-\u{2069}]",
    )
    .unwrap()
});
static BLANK_LINES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n{3,}").unwrap());

pub const GENDERS: [&str; 3] = ["homme", "femme", "autre"];
/// Surnom de la tuile, sans ses emojis.
pub const TILE_NAME_MAX_LENGTH: usize = 24;
/// Surnom et emojis ensemble : une simple limite de sécurité (des centaines d'emojis).
pub const TILE_TEXT_MAX_LENGTH: usize = 2000;
pub const PROFILE_MESSAGE_MAX_LENGTH: usize = 255;

/// Téléphone : espaces retirés, vide = aucun.
fn clean_phone(checks: &mut Checks, value: &mut Option<String>) {
    let Some(raw) = value.as_ref() else {
        return;
    };
    if !checks.max_len(&["phone"], raw, 20) {
        return;
    }
    let trimmed = raw.trim().to_owned();
    if !trimmed.is_empty() && !PHONE.is_match(&trimmed) {
        checks.error(&["phone"], "Numéro de téléphone invalide.", raw.as_str());
        return;
    }
    *value = (!trimmed.is_empty()).then_some(trimmed);
}

fn clean_email(checks: &mut Checks, value: &mut Option<String>) {
    let Some(raw) = value.as_ref() else {
        return;
    };
    if !checks.max_len(&["email"], raw, 254) {
        return;
    }
    let trimmed = raw.trim().to_owned();
    if trimmed.is_empty() {
        *value = None;
    } else if !EMAIL.is_match(&trimmed) {
        checks.error(&["email"], "Adresse e-mail invalide.", raw.as_str());
    } else {
        *value = Some(trimmed);
    }
}

/// Compétences : 20 au plus, espaces retirés, vides et doublons enlevés.
fn clean_competencies(checks: &mut Checks, value: &mut Vec<String>) {
    if !checks.max_items(&["competencies"], value, 20) {
        return;
    }
    let mut cleaned: Vec<String> = Vec::new();
    for item in value.iter().map(|item| item.trim()).filter(|item| !item.is_empty()) {
        if item.chars().count() > 40 {
            checks.error(
                &["competencies"],
                "Chaque compétence doit faire 40 caractères maximum.",
                &*value,
            );
            return;
        }
        if !cleaned.iter().any(|c| c == item) {
            cleaned.push(item.to_owned());
        }
    }
    *value = cleaned;
}

fn check_gender(checks: &mut Checks, value: Option<&str>) {
    if let Some(gender) = value {
        checks.one_of(&["gender"], gender, &GENDERS);
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EmployeeCreateRequest {
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub arrival_date: Option<InputDate>,
    #[serde(default)]
    pub gender: Option<String>,
    #[serde(default)]
    pub birth_date: Option<InputDate>,
    #[serde(default)]
    pub diploma: bool,
    #[serde(default)]
    pub boat_license: bool,
    #[serde(default)]
    pub boat_license_date: Option<InputDate>,
    #[serde(default)]
    pub helicopter_license: bool,
    #[serde(default)]
    pub helicopter_license_date: Option<InputDate>,
    #[serde(default)]
    pub competencies: Vec<String>,
    #[serde(default)]
    pub grade_id: Option<i32>,
    #[serde(default)]
    pub account_user_id: Option<i32>,
}

impl Input for EmployeeCreateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if checks.max_len(&["first_name"], &self.first_name, 64) {
            self.first_name = self.first_name.trim().to_owned();
            if self.first_name.is_empty() {
                checks.error(&["first_name"], "Le prénom est obligatoire.", "");
            }
        }
        if checks.max_len(&["last_name"], &self.last_name, 64) {
            self.last_name = self.last_name.trim().to_owned();
        }
        clean_phone(checks, &mut self.phone);
        clean_email(checks, &mut self.email);
        check_gender(checks, self.gender.as_deref());
        clean_competencies(checks, &mut self.competencies);
    }
}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EmployeeUpdateRequest {
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub first_name: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub last_name: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub phone: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub email: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<chrono::NaiveDate>)]
    pub arrival_date: Patch<InputDate>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub gender: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<chrono::NaiveDate>)]
    pub birth_date: Patch<InputDate>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub diploma: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub boat_license: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<chrono::NaiveDate>)]
    pub boat_license_date: Patch<InputDate>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub helicopter_license: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<chrono::NaiveDate>)]
    pub helicopter_license_date: Patch<InputDate>,
    #[serde(default)]
    #[schema(value_type = Option<Vec<String>>)]
    pub competencies: Patch<Vec<String>>,
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    pub is_active: Patch<bool>,
    #[serde(default)]
    #[schema(value_type = Option<i32>)]
    pub grade_id: Patch<i32>,
    #[serde(default)]
    #[schema(value_type = Option<i32>)]
    pub account_user_id: Patch<i32>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub display_name: Patch<String>,
}

impl Input for EmployeeUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        if let Patch::Value(name) = &mut self.first_name
            && checks.max_len(&["first_name"], name, 64)
        {
            *name = name.trim().to_owned();
            if name.is_empty() {
                checks.error(&["first_name"], "Le prénom ne peut pas être vide.", "");
            }
        }
        if let Patch::Value(name) = &mut self.last_name
            && checks.max_len(&["last_name"], name, 64)
        {
            *name = name.trim().to_owned();
        }
        if let Patch::Value(name) = &self.display_name
            && checks.max_len(&["display_name"], name, TILE_TEXT_MAX_LENGTH)
        {
            let trimmed = name.trim().to_owned();
            self.display_name = if trimmed.is_empty() {
                Patch::Null
            } else {
                Patch::Value(trimmed)
            };
        }
        if let Patch::Value(phone) = &self.phone {
            let mut value = Some(phone.clone());
            clean_phone(checks, &mut value);
            self.phone = value.map_or(Patch::Null, Patch::Value);
        }
        if let Patch::Value(email) = &self.email {
            let mut value = Some(email.clone());
            clean_email(checks, &mut value);
            self.email = value.map_or(Patch::Null, Patch::Value);
        }
        check_gender(checks, self.gender.value().map(String::as_str));
        if let Patch::Value(list) = &mut self.competencies {
            clean_competencies(checks, list);
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EmployeeAccountLinkRequest {
    /// Obligatoire ; `null` délie le compte.
    #[serde(deserialize_with = "crate::utils::patch::nullable")]
    #[schema(required = true)]
    pub account_user_id: Option<i32>,
}

impl Input for EmployeeAccountLinkRequest {}

/// Surnom puis emojis de la tuile du compte connecté ; sans surnom : le prénom.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MyTileUpdateRequest {
    #[serde(default)]
    pub display_name: Option<String>,
}

impl Input for MyTileUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        let Some(raw) = self.display_name.clone() else {
            return;
        };
        if !checks.max_len(&["display_name"], &raw, TILE_TEXT_MAX_LENGTH) {
            return;
        }
        if TILE_NAME_FORBIDDEN.is_match(&raw) {
            checks.error(
                &["display_name"],
                "Le nom contient un caractère non autorisé.",
                raw.as_str(),
            );
            return;
        }
        let value = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if split_tile_name(&value).0.chars().count() > TILE_NAME_MAX_LENGTH {
            checks.error(
                &["display_name"],
                &format!("Surnom : {TILE_NAME_MAX_LENGTH} caractères au plus."),
                raw.as_str(),
            );
            return;
        }
        self.display_name = (!value.is_empty()).then_some(value);
    }
}

/// Description du compte connecté ; vide ou absente : pas de description.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ProfileMessageUpdateRequest {
    #[serde(default)]
    pub message: Option<String>,
}

impl Input for ProfileMessageUpdateRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        let Some(raw) = self.message.clone() else {
            return;
        };
        if !checks.max_len(&["message"], &raw, 1024) {
            return;
        }
        let value = raw.replace("\r\n", "\n").replace('\r', "\n").replace('\t', " ");
        if PROFILE_MESSAGE_FORBIDDEN.is_match(&value) {
            checks.error(
                &["message"],
                "La description contient un caractère non autorisé.",
                raw.as_str(),
            );
            return;
        }
        let joined = value.split('\n').map(str::trim_end).collect::<Vec<_>>().join("\n");
        let value = BLANK_LINES.replace_all(&joined, "\n\n").trim().to_owned();
        if value.chars().count() > PROFILE_MESSAGE_MAX_LENGTH {
            checks.error(
                &["message"],
                &format!("{PROFILE_MESSAGE_MAX_LENGTH} caractères au plus (un emoji en compte parfois plusieurs)."),
                raw.as_str(),
            );
            return;
        }
        self.message = (!value.is_empty()).then_some(value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prepare<T: Input>(mut value: T) -> (T, bool) {
        let mut checks = Checks::new();
        value.prepare(&mut checks);
        let ok = checks.is_ok();
        (value, ok)
    }

    #[test]
    fn tile_name_is_collapsed_and_limited() {
        let (r, ok) = prepare(MyTileUpdateRequest {
            display_name: Some("  Doc   Sam ".into()),
        });
        assert!(ok);
        assert_eq!(r.display_name.as_deref(), Some("Doc Sam"));
        let (_, ok) = prepare(MyTileUpdateRequest {
            display_name: Some("a\u{202e}b".into()),
        });
        assert!(!ok);
        let (_, ok) = prepare(MyTileUpdateRequest {
            display_name: Some("x".repeat(25)),
        });
        assert!(!ok);
        // Les emojis ne comptent pas dans la longueur du surnom.
        let (_, ok) = prepare(MyTileUpdateRequest {
            display_name: Some(format!("{} {}", "x".repeat(24), "👩‍⚕️".repeat(100))),
        });
        assert!(ok);
    }

    #[test]
    fn profile_message_is_cleaned() {
        let (r, ok) = prepare(ProfileMessageUpdateRequest {
            message: Some(" a  \r\n\r\n\r\n\tb ".into()),
        });
        assert!(ok);
        assert_eq!(r.message.as_deref(), Some("a\n\n b"));
        let (r, _) = prepare(ProfileMessageUpdateRequest {
            message: Some("   ".into()),
        });
        assert_eq!(r.message, None);
    }

    #[test]
    fn competencies_are_deduplicated() {
        let mut checks = Checks::new();
        let mut list = vec![" A ".to_owned(), "A".into(), "".into(), "B".into()];
        clean_competencies(&mut checks, &mut list);
        assert_eq!(list, vec!["A", "B"]);
    }
}

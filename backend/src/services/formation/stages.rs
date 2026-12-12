//! Étapes de la page Formation : un grade « Période d'essai » est à l'étape
//! `trial`, un grade « En formation » à l'étape `training`. Les modules sont
//! rangés par étape selon leur type.
//!
//! L'emoji d'un module ne compte que pour un employé à l'étape du module ;
//! pour les autres, c'est celui du pôle ou de la spécialité qui le partage.

use sqlx::PgExecutor;

use crate::models::employee::Employee;
use crate::models::formation::InternModule;

pub const TRIAL: &str = "trial";
pub const TRAINING: &str = "training";
pub const TRIAL_CATEGORIES: [&str; 4] = ["basics", "tools", "interventions", "injuries"];
pub const TRAINING_CATEGORIES: [&str; 2] = ["mandatory", "optional"];

/// Étape d'un type de module.
pub fn category_stage(category: &str) -> &'static str {
    if TRIAL_CATEGORIES.contains(&category) {
        TRIAL
    } else {
        TRAINING
    }
}

pub fn module_stage(module: &InternModule) -> &'static str {
    category_stage(&module.category)
}

/// Étape de l'employé selon son grade, ou aucune.
pub fn employee_stage(employee: &Employee) -> Option<&'static str> {
    let grade = employee.grade.as_ref()?;
    if grade.is_trial {
        Some(TRIAL)
    } else if grade.is_training {
        Some(TRAINING)
    } else {
        None
    }
}

/// Emojis des modules de chaque étape.
#[derive(Clone, Debug, Default)]
pub struct ModuleEmojis {
    pub trial: Vec<String>,
    pub training: Vec<String>,
}

impl ModuleEmojis {
    pub fn of(&self, stage: &str) -> &[String] {
        if stage == TRIAL {
            &self.trial
        } else {
            &self.training
        }
    }
}

pub async fn module_emojis_by_stage(
    db: impl PgExecutor<'_>,
) -> sqlx::Result<ModuleEmojis> {
    let mut emojis = ModuleEmojis::default();
    for module in InternModule::with_emoji(db).await? {
        if let Some(emoji) = module.emoji.clone() {
            if module_stage(&module) == TRIAL {
                emojis.trial.push(emoji);
            } else {
                emojis.training.push(emoji);
            }
        }
    }
    Ok(emojis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_map_to_stages() {
        assert_eq!(category_stage("basics"), TRIAL);
        assert_eq!(category_stage("injuries"), TRIAL);
        assert_eq!(category_stage("mandatory"), TRAINING);
        assert_eq!(category_stage("anything"), TRAINING);
    }
}

//! Mise à niveau des données au démarrage, reprise de l'ancienne API
//! (`init_db`) : reprises de colonnes ajoutées, migrations ponctuelles de
//! droits, valeurs par défaut injectées une seule fois et lignes uniques du
//! Dispatch. Tout est idempotent ; rien n'est supprimé.

use chrono::Utc;
use sqlx::{Acquire, PgPool, Row};

use super::Tx;
use super::defaults::{FORMATION, INTERVENTION};
use crate::utils::json::py_dumps;

/// Pages encore à cocher dans un rôle (voir `middleware::auth::PAGE_KEYS`).
const PAGE_KEYS: [&str; 2] = ["direction", "administration"];

/// Lignes du Dispatch toujours présentes, dans l'ordre de l'ancien tableur.
pub const DEFAULT_SLOTS: [(&str, &str, i32); 7] = [
    ("centrale", "Centrale", -100),
    ("hopital", "Hôpital", -90),
    ("astreinte", "Astreinte", -80),
    ("conges", "Congés", -70),
    ("ipt", "IPT", -60),
    ("astreinte-fin", "Astreinte fin de service", -50),
    ("pause", "Pause", -40),
];

pub async fn run(pool: &PgPool) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    users(&mut tx).await?;
    roles(&mut tx).await?;
    employees(&mut tx).await?;
    grades(&mut tx).await?;
    access(&mut tx).await?;
    dispatch(&mut tx).await?;
    agenda(&mut tx).await?;
    documents(&mut tx).await?;
    intervention_statuses(&mut tx).await?;
    formation(&mut tx).await?;
    tx.commit().await?;

    let mut tx = pool.begin().await?;
    backfill_employees(&mut tx).await?;
    singletons(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}

async fn column_exists(tx: &mut Tx<'_>, table: &str, column: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns \
         WHERE table_schema = current_schema() AND table_name = $1 AND column_name = $2)",
    )
    .bind(table)
    .bind(column)
    .fetch_one(&mut **tx)
    .await
}

async fn table_exists(tx: &mut Tx<'_>, table: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM information_schema.tables \
         WHERE table_schema = current_schema() AND table_name = $1)",
    )
    .bind(table)
    .fetch_one(&mut **tx)
    .await
}

async fn setting_exists(tx: &mut Tx<'_>, key: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM application_settings WHERE key = $1)",
    )
    .bind(key)
    .fetch_one(&mut **tx)
    .await
}

async fn mark_setting(tx: &mut Tx<'_>, key: &str) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO application_settings (key, value, updated_at) VALUES ($1, 'true', $2) ON CONFLICT (key) DO NOTHING")
        .bind(key)
        .bind(Utc::now())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn users(tx: &mut Tx<'_>) -> sqlx::Result<()> {
    // Lignes créées avant l'ajout de ces colonnes.
    for statement in [
        "UPDATE users SET status = 'active' WHERE status IS NULL OR status = ''",
        "UPDATE users SET competencies = '[]' WHERE competencies IS NULL OR competencies = ''",
        "UPDATE users SET phone = '' WHERE phone IS NULL",
    ] {
        sqlx::query(statement).execute(&mut **tx).await?;
    }
    Ok(())
}

async fn roles(tx: &mut Tx<'_>) -> sqlx::Result<()> {
    // Seules les pages encore à cocher restent dans les rôles.
    let rows = sqlx::query("SELECT id, pages FROM roles")
        .fetch_all(&mut **tx)
        .await?;
    for row in rows {
        let id: i32 = row.get("id");
        let raw: Option<String> = row.get("pages");
        let parsed: Option<serde_json::Value> =
            raw.as_deref().and_then(|r| serde_json::from_str(r).ok());
        let pages: Vec<serde_json::Value> = match parsed {
            Some(serde_json::Value::Array(items)) => items,
            _ => Vec::new(),
        };
        let kept: Vec<String> = pages
            .iter()
            .filter_map(|page| page.as_str())
            .filter(|page| PAGE_KEYS.contains(page))
            .map(str::to_owned)
            .collect();
        let unchanged = kept.len() == pages.len();
        if !unchanged {
            sqlx::query("UPDATE roles SET pages = $1 WHERE id = $2")
                .bind(py_dumps(&kept))
                .bind(id)
                .execute(&mut **tx)
                .await?;
        }
    }
    // Ancien rôle unique (users.role_id) : repris dans user_roles puis vidé.
    if column_exists(tx, "users", "role_id").await? {
        sqlx::query(
            "INSERT INTO user_roles (user_id, role_id) \
             SELECT u.id, u.role_id FROM users u \
             WHERE u.role_id IS NOT NULL \
               AND EXISTS (SELECT 1 FROM roles r WHERE r.id = u.role_id) \
               AND NOT EXISTS (SELECT 1 FROM user_roles ur WHERE ur.user_id = u.id AND ur.role_id = u.role_id)",
        )
        .execute(&mut **tx)
        .await?;
        sqlx::query("UPDATE users SET role_id = NULL WHERE role_id IS NOT NULL")
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

async fn employees(tx: &mut Tx<'_>) -> sqlx::Result<()> {
    for statement in [
        "UPDATE employees SET diploma = FALSE WHERE diploma IS NULL",
        "UPDATE employees SET boat_license = FALSE WHERE boat_license IS NULL",
        "UPDATE employees SET helicopter_license = FALSE WHERE helicopter_license IS NULL",
    ] {
        sqlx::query(statement).execute(&mut **tx).await?;
    }
    Ok(())
}

async fn grade_permissions(
    tx: &mut Tx<'_>,
) -> sqlx::Result<Vec<(i32, Option<Vec<serde_json::Value>>)>> {
    let rows = sqlx::query("SELECT id, permissions FROM grades")
        .fetch_all(&mut **tx)
        .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let raw: Option<String> = row.get("permissions");
            let parsed =
                serde_json::from_str::<serde_json::Value>(raw.as_deref().unwrap_or("[]")).ok();
            let list = match parsed {
                Some(serde_json::Value::Array(items)) => Some(items),
                _ => None,
            };
            (row.get("id"), list)
        })
        .collect())
}

async fn grades(tx: &mut Tx<'_>) -> sqlx::Result<()> {
    // « État et fréquences » est devenu deux droits : une seule fois, un grade
    // qui avait l'ancien reçoit aussi celui des fréquences.
    let key = "grade_frequencies_permission_split";
    if !setting_exists(tx, key).await? {
        for (id, permissions) in grade_permissions(tx).await? {
            let Some(mut permissions) = permissions else {
                continue;
            };
            let state = serde_json::Value::from("dispatch.manage_state");
            let frequencies = serde_json::Value::from("dispatch.manage_frequencies");
            let Some(index) = permissions.iter().position(|p| *p == state) else {
                continue;
            };
            if permissions.contains(&frequencies) {
                continue;
            }
            permissions.insert(index + 1, frequencies);
            sqlx::query("UPDATE grades SET permissions = $1 WHERE id = $2")
                .bind(py_dumps(&permissions))
                .bind(id)
                .execute(&mut **tx)
                .await?;
        }
        mark_setting(tx, key).await?;
    }
    // Nouveaux droits du Dispatch, une seule fois et sans rien retirer :
    // « Prise de note centrale » pour tous ; « Tuiles temporaires » pour qui
    // avait « Déplacer les tuiles ».
    let key = "grade_note_temporary_permissions";
    if !setting_exists(tx, key).await? {
        for (id, permissions) in grade_permissions(tx).await? {
            let permissions = permissions.unwrap_or_default();
            let mut added = permissions.clone();
            let note = serde_json::Value::from("dispatch.manage_note");
            let assignments = serde_json::Value::from("dispatch.manage_assignments");
            let temporary = serde_json::Value::from("dispatch.manage_temporary");
            if !added.contains(&note) {
                added.push(note);
            }
            if added.contains(&assignments) && !added.contains(&temporary) {
                added.push(temporary);
            }
            if added != permissions {
                sqlx::query("UPDATE grades SET permissions = $1 WHERE id = $2")
                    .bind(py_dumps(&added))
                    .bind(id)
                    .execute(&mut **tx)
                    .await?;
            }
        }
        mark_setting(tx, key).await?;
    }
    Ok(())
}

async fn access(tx: &mut Tx<'_>) -> sqlx::Result<()> {
    // Sans aucun super-admin, le plus ancien compte le devient.
    sqlx::query(
        "UPDATE users SET is_super_admin = TRUE \
         WHERE id = (SELECT id FROM users ORDER BY created_at ASC, id ASC LIMIT 1) \
         AND NOT EXISTS (SELECT 1 FROM users WHERE is_super_admin = TRUE)",
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn dispatch(tx: &mut Tx<'_>) -> sqlx::Result<()> {
    // Ancien statut « à prendre » : plus de statut.
    sqlx::query(
        "UPDATE dispatch_slots SET status = NULL \
         WHERE lower(trim(status)) IN ('a_prendre', 'a prendre') \
         OR upper(trim(status)) LIKE '%A PRENDRE%'",
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn agenda(tx: &mut Tx<'_>) -> sqlx::Result<()> {
    // Agendas par défaut, sur une base qui n'en a jamais eu.
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM agenda_calendars")
        .fetch_one(&mut **tx)
        .await?;
    if count == 0 {
        for (position, (name, color)) in [("Événements", "#58ad7b"), ("Congés", "#5b8def")]
            .iter()
            .enumerate()
        {
            sqlx::query("INSERT INTO agenda_calendars (name, color, position, created_at) VALUES ($1, $2, $3, CURRENT_TIMESTAMP)")
                .bind(name)
                .bind(color)
                .bind(position as i32)
                .execute(&mut **tx)
                .await?;
        }
    }
    // Agenda des congés, permanent : celui nommé « Congés », sinon un nouveau.
    sqlx::query(
        "UPDATE agenda_calendars SET kind = 'leave' WHERE id = ( \
             SELECT id FROM agenda_calendars WHERE lower(name) = lower('Congés') ORDER BY position, id LIMIT 1 \
         ) AND NOT EXISTS (SELECT 1 FROM agenda_calendars WHERE kind = 'leave')",
    )
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO agenda_calendars (name, color, position, kind, created_at) \
         SELECT 'Congés', '#5b8def', COALESCE(max(position), 0) + 1, 'leave', CURRENT_TIMESTAMP \
         FROM agenda_calendars HAVING NOT COALESCE(bool_or(kind = 'leave'), FALSE)",
    )
    .execute(&mut **tx)
    .await?;
    let first: Option<i32> =
        sqlx::query_scalar("SELECT id FROM agenda_calendars ORDER BY position, id LIMIT 1")
            .fetch_optional(&mut **tx)
            .await?;
    sqlx::query("UPDATE agenda_events SET calendar_id = $1 WHERE calendar_id IS NULL")
        .bind(first)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn documents(tx: &mut Tx<'_>) -> sqlx::Result<()> {
    if !column_exists(tx, "documents", "ocr_pending").await? {
        sqlx::query("ALTER TABLE documents ADD COLUMN ocr_pending BOOLEAN DEFAULT false NOT NULL")
            .execute(&mut **tx)
            .await?;
        // Une seule fois : fichiers envoyés avant l'OCR, peut-être des images ou des scans.
        sqlx::query(
            "UPDATE documents SET ocr_pending = true \
             WHERE content_type = 'application/pdf' OR content_type LIKE 'image/%' \
             OR (content_indexed = false AND content_type = 'application/octet-stream')",
        )
        .execute(&mut **tx)
        .await?;
    }
    // Un seul élément d'un nom donné par dossier (majuscules ignorées). Un
    // doublon existant empêche l'index : l'API démarre quand même.
    for (name, statement) in [
        (
            "uq_document_folders_name",
            "CREATE UNIQUE INDEX IF NOT EXISTS uq_document_folders_name ON document_folders (COALESCE(parent_id, 0), lower(name))",
        ),
        (
            "uq_documents_name",
            "CREATE UNIQUE INDEX IF NOT EXISTS uq_documents_name ON documents (COALESCE(folder_id, 0), lower(name))",
        ),
    ] {
        sqlx::query("SAVEPOINT document_index")
            .execute(&mut **tx)
            .await?;
        match sqlx::query(statement).execute(&mut **tx).await {
            Ok(_) => {
                sqlx::query("RELEASE SAVEPOINT document_index")
                    .execute(&mut **tx)
                    .await?;
            }
            Err(error) => {
                sqlx::query("ROLLBACK TO SAVEPOINT document_index")
                    .execute(&mut **tx)
                    .await?;
                tracing::warn!(index = name, %error, "index d'unicité des noms de Documents non créé (doublons existants ?)");
            }
        }
    }
    Ok(())
}

async fn intervention_statuses(tx: &mut Tx<'_>) -> sqlx::Result<()> {
    if !column_exists(tx, "intervention_statuses", "kind").await? {
        sqlx::query("ALTER TABLE intervention_statuses ADD COLUMN kind VARCHAR(16) DEFAULT 'status' NOT NULL")
            .execute(&mut **tx)
            .await?;
        // Les lieux d'origine (BCES, Zombie…) rejoignent les lieux, une fois.
        for (order, (key, _, _)) in INTERVENTION.places.iter().enumerate() {
            sqlx::query(
                r#"UPDATE intervention_statuses SET kind = $1, "order" = $2 WHERE key = $3"#,
            )
            .bind(&INTERVENTION.place_kind)
            .bind(order as i32)
            .bind(key)
            .execute(&mut **tx)
            .await?;
        }
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM intervention_statuses")
        .fetch_one(&mut **tx)
        .await?;
    if count > 0 {
        return Ok(());
    }
    let mut orders = std::collections::HashMap::<&str, i32>::new();
    let now = Utc::now();
    for (key, label, emoji, is_primo, kind) in &INTERVENTION.statuses {
        let order = orders
            .entry(kind.as_str())
            .and_modify(|o| *o += 1)
            .or_insert(0);
        sqlx::query(
            r#"INSERT INTO intervention_statuses (key, label, emoji, color, is_primo, kind, "order", created_at)
               VALUES ($1, $2, $3, NULL, $4, $5, $6, $7)"#,
        )
        .bind(key)
        .bind(label)
        .bind(emoji)
        .bind(is_primo)
        .bind(kind)
        .bind(*order)
        .bind(now)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn seed_modules(
    tx: &mut Tx<'_>,
    key: &str,
    modules: &[(String, String)],
) -> sqlx::Result<()> {
    if setting_exists(tx, key).await? {
        return Ok(());
    }
    let now = Utc::now();
    for (category, name) in modules {
        sqlx::query("INSERT INTO intern_modules (category, name, emoji, is_required, created_at) VALUES ($1, $2, NULL, $3, $4)")
            .bind(category)
            .bind(name)
            .bind(FORMATION.required_categories.contains(category))
            .bind(now)
            .execute(&mut **tx)
            .await?;
    }
    mark_setting(tx, key).await
}

async fn formation(tx: &mut Tx<'_>) -> sqlx::Result<()> {
    let now = Utc::now();
    seed_modules(tx, "intern_defaults_seeded", &FORMATION.intern_modules).await?;
    if !setting_exists(tx, "intern_questions_seeded").await? {
        for (question, answer) in &FORMATION.questions {
            sqlx::query(
                "INSERT INTO intern_questions (question, answer, created_at) VALUES ($1, $2, $3)",
            )
            .bind(question)
            .bind(answer)
            .bind(now)
            .execute(&mut **tx)
            .await?;
        }
        mark_setting(tx, "intern_questions_seeded").await?;
    }
    seed_modules(tx, "resident_defaults_seeded", &FORMATION.resident_modules).await?;
    // Modules créés avant la case « Obligatoire ».
    if !setting_exists(tx, "intern_required_seeded").await? {
        sqlx::query("UPDATE intern_modules SET is_required = TRUE WHERE category = ANY($1)")
            .bind(&FORMATION.required_categories)
            .execute(&mut **tx)
            .await?;
        mark_setting(tx, "intern_required_seeded").await?;
    }
    if !setting_exists(tx, "intern_criteria_seeded").await? {
        for (stage, criteria) in &FORMATION.criteria {
            for (key, label) in criteria {
                sqlx::query("INSERT INTO intern_simulation_criteria (stage, key, label, created_at) VALUES ($1, $2, $3, $4)")
                    .bind(stage)
                    .bind(key)
                    .bind(label)
                    .bind(now)
                    .execute(&mut **tx)
                    .await?;
            }
        }
        mark_setting(tx, "intern_criteria_seeded").await?;
    }
    Ok(())
}

async fn backfill_employees(tx: &mut Tx<'_>) -> sqlx::Result<()> {
    let linked: Vec<(i32, i32)> = sqlx::query_as(
        "SELECT id, account_user_id FROM employees WHERE account_user_id IS NOT NULL",
    )
    .fetch_all(&mut **tx)
    .await?;
    let by_user: std::collections::HashMap<i32, i32> =
        linked.into_iter().map(|(id, user)| (user, id)).collect();

    // Anciennes affectations par compte (table dispatch_assignments).
    if table_exists(tx, "dispatch_assignments").await? {
        let legacy = sqlx::query(
            r#"SELECT slot_id, user_id, "order", created_at FROM dispatch_assignments ORDER BY id"#,
        )
        .fetch_all(&mut **tx)
        .await?;
        let mut assigned: std::collections::HashSet<i32> =
            sqlx::query_scalar::<_, i32>("SELECT employee_id FROM dispatch_employee_assignments")
                .fetch_all(&mut **tx)
                .await?
                .into_iter()
                .collect();
        for row in legacy {
            let user_id: Option<i32> = row.try_get("user_id").ok();
            let Some(employee_id) = user_id.and_then(|id| by_user.get(&id).copied()) else {
                continue;
            };
            if !assigned.insert(employee_id) {
                continue;
            }
            let created_at: chrono::DateTime<Utc> = row
                .try_get::<Option<chrono::DateTime<Utc>>, _>("created_at")
                .ok()
                .flatten()
                .unwrap_or_else(Utc::now);
            sqlx::query(
                r#"INSERT INTO dispatch_employee_assignments (slot_id, employee_id, "order", astreinte_fin_from_astreinte, created_at)
                   VALUES ($1, $2, $3, FALSE, $4)"#,
            )
            .bind(row.try_get::<i32, _>("slot_id").unwrap_or_default())
            .bind(employee_id)
            .bind(row.try_get::<i32, _>("order").unwrap_or_default())
            .bind(created_at)
            .execute(&mut **tx)
            .await?;
        }
    }

    // Radios attribuées à un compte : reprises sur l'employé du compte.
    let radios: Vec<(i32, Option<i32>)> =
        sqlx::query_as("SELECT id, doctor_id FROM dispatch_radios WHERE employee_id IS NULL AND doctor_id IS NOT NULL")
            .fetch_all(&mut **tx)
            .await?;
    for (radio_id, doctor_id) in radios {
        if let Some(employee_id) = doctor_id.and_then(|id| by_user.get(&id).copied()) {
            sqlx::query("UPDATE dispatch_radios SET employee_id = $1 WHERE id = $2")
                .bind(employee_id)
                .bind(radio_id)
                .execute(&mut **tx)
                .await?;
        }
    }
    Ok(())
}

/// Retire un éventuel « MHz » ; une fréquence vide reste vide.
pub fn frequency_value(value: Option<&str>) -> Option<String> {
    let value = value?;
    let trimmed = value.trim_end();
    let cut = trimmed.len().saturating_sub(3);
    let without = if trimmed.is_char_boundary(cut) && trimmed[cut..].eq_ignore_ascii_case("mhz") {
        &trimmed[..cut]
    } else {
        trimmed
    };
    let cleaned = without.trim();
    (!cleaned.is_empty()).then(|| cleaned.to_owned())
}

async fn singletons(tx: &mut Tx<'_>) -> sqlx::Result<()> {
    let now = Utc::now();
    sqlx::query(
        "INSERT INTO dispatch_state (id, hospital_status, lses_status, safd_status, freq_bces, freq_shared, radio_codes, updated_at) \
         VALUES (1, 'ouvert', 'ferme', 'disponible', NULL, NULL, '', $1) ON CONFLICT (id) DO NOTHING",
    )
    .bind(now)
    .execute(&mut **tx)
    .await?;
    let frequencies: Option<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT freq_bces, freq_shared FROM dispatch_state WHERE id = 1")
            .fetch_optional(&mut **tx)
            .await?;
    if let Some((bces, shared)) = frequencies {
        let (new_bces, new_shared) = (
            frequency_value(bces.as_deref()),
            frequency_value(shared.as_deref()),
        );
        if new_bces != bces || new_shared != shared {
            sqlx::query("UPDATE dispatch_state SET freq_bces = $1, freq_shared = $2, updated_at = $3 WHERE id = 1")
                .bind(new_bces)
                .bind(new_shared)
                .bind(now)
                .execute(&mut **tx)
                .await?;
        }
    }
    sqlx::query("INSERT INTO dispatch_notes (id, content, updated_at) VALUES (1, '', $1) ON CONFLICT (id) DO NOTHING")
        .bind(now)
        .execute(&mut **tx)
        .await?;
    // Les identifiants posés à la main ne font pas avancer la séquence.
    for table in ["dispatch_state", "dispatch_notes"] {
        let statement = format!(
            "SELECT setval(pg_get_serial_sequence('{table}', 'id'), GREATEST((SELECT MAX(id) FROM {table}), 1))"
        );
        // Point de sauvegarde : un échec ici ne doit pas bloquer la transaction.
        let mut savepoint = tx.begin().await?;
        match sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(&mut *savepoint)
            .await
        {
            Ok(_) => savepoint.commit().await?,
            Err(error) => {
                tracing::warn!(table, %error, "séquence d'identifiants non ajustée");
                savepoint.rollback().await?;
            }
        }
    }

    for (kind, title, order) in DEFAULT_SLOTS {
        let found: Option<i32> =
            sqlx::query_scalar("SELECT id FROM dispatch_slots WHERE kind = $1 ORDER BY id LIMIT 1")
                .bind(kind)
                .fetch_optional(&mut **tx)
                .await?;
        match found {
            Some(id) => {
                // Ordre normalisé des lignes créées avant cette table.
                sqlx::query(
                    r#"UPDATE dispatch_slots SET "order" = $1 WHERE id = $2 AND "order" <> $1"#,
                )
                .bind(order)
                .bind(id)
                .execute(&mut **tx)
                .await?;
            }
            None => {
                sqlx::query(
                    r#"INSERT INTO dispatch_slots (kind, title, "order", created_at, updated_at) VALUES ($1, $2, $3, $4, $4)"#,
                )
                .bind(kind)
                .bind(title)
                .bind(order)
                .bind(now)
                .execute(&mut **tx)
                .await?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::frequency_value;

    #[test]
    fn frequency_strips_mhz() {
        assert_eq!(frequency_value(Some("147.5 MHz")), Some("147.5".into()));
        assert_eq!(frequency_value(Some("147.5mhz ")), Some("147.5".into()));
        assert_eq!(frequency_value(Some("  ")), None);
        assert_eq!(frequency_value(None), None);
        assert_eq!(frequency_value(Some("570")), Some("570".into()));
    }
}

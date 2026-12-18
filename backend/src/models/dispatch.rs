//! Dispatch : cases (interventions et cases fixes), affectations, radios,
//! état (hôpital, LSES, SAFD, fréquences) et prise de note centrale.

use std::collections::HashMap;

use crate::utils::fields::casefold;
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgConnection, PgExecutor};

pub const SLOT_COLUMNS: &str = "id, kind, title, status, zip_code, consultation_room, location, type_label, \"order\", created_at, updated_at";

#[derive(Clone, Debug, FromRow)]
pub struct DispatchSlot {
    pub id: i32,
    pub kind: String,
    pub title: Option<String>,
    pub status: Option<String>,
    pub zip_code: Option<String>,
    pub consultation_room: Option<String>,
    pub location: Option<String>,
    pub type_label: Option<String>,
    pub order: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, FromRow)]
pub struct DispatchAssignment {
    pub id: i32,
    pub slot_id: i32,
    pub employee_id: i32,
    pub order: i32,
    pub astreinte_fin_from_astreinte: bool,
    pub created_at: DateTime<Utc>,
}

pub const ASSIGNMENT_COLUMNS: &str =
    "id, slot_id, employee_id, \"order\", astreinte_fin_from_astreinte, created_at";

/// Case et ses affectations (par ordre).
#[derive(Clone, Debug)]
pub struct SlotWithAssignments {
    pub slot: DispatchSlot,
    pub assignments: Vec<DispatchAssignment>,
}

pub const RADIO_COLUMNS: &str = "id, serial, doctor_id, employee_id, is_on, is_loading, is_direction, \"order\", updated_at";

#[derive(Clone, Debug, FromRow)]
pub struct DispatchRadio {
    pub id: i32,
    pub serial: String,
    pub doctor_id: Option<i32>,
    pub employee_id: Option<i32>,
    pub is_on: bool,
    pub is_loading: bool,
    pub is_direction: bool,
    pub order: i32,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, FromRow)]
pub struct DispatchState {
    pub id: i32,
    pub hospital_status: String,
    pub lses_status: String,
    /// Centrale du LSES, lue dans le Sheet avec le statut.
    pub lses_central: String,
    pub safd_status: String,
    pub freq_bces: Option<String>,
    pub freq_shared: Option<String>,
    pub radio_codes: String,
    /// Dernière « répa flotte » (flotte vidée). Posée seulement par `mark_fleet_repaired`.
    pub fleet_repaired_at: Option<DateTime<Utc>>,
    /// Entreprise de la dernière répa flotte.
    pub fleet_repaired_company: Option<String>,
    pub updated_at: DateTime<Utc>,
}

const STATE_COLUMNS: &str = "id, hospital_status, lses_status, lses_central, safd_status, freq_bces, freq_shared, radio_codes, fleet_repaired_at, fleet_repaired_company, updated_at";

impl DispatchSlot {
    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {SLOT_COLUMNS} FROM dispatch_slots WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn find_for_update(
        db: &mut PgConnection,
        id: i32,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {SLOT_COLUMNS} FROM dispatch_slots WHERE id = $1 FOR UPDATE"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {SLOT_COLUMNS} FROM dispatch_slots ORDER BY \"order\", id"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn next_order(db: impl PgExecutor<'_>) -> sqlx::Result<i32> {
        let last: Option<i32> = sqlx::query_scalar(
            "SELECT \"order\" FROM dispatch_slots ORDER BY \"order\" DESC LIMIT 1",
        )
        .fetch_optional(db)
        .await?;
        Ok(last.map_or(0, |order| order + 1))
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        kind: &str,
        title: &str,
        order: i32,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO dispatch_slots (kind, title, \"order\", created_at, updated_at) \
             VALUES ($1, $2, $3, now(), now()) RETURNING {SLOT_COLUMNS}"
        )))
        .bind(kind)
        .bind(title)
        .bind(order)
        .fetch_one(db)
        .await
    }

    /// Enregistre les champs modifiables.
    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE dispatch_slots SET title = $2, status = $3, zip_code = $4, consultation_room = $5, \
             location = $6, type_label = $7, updated_at = now() WHERE id = $1 RETURNING {SLOT_COLUMNS}"
        )))
        .bind(self.id)
        .bind(&self.title)
        .bind(&self.status)
        .bind(&self.zip_code)
        .bind(&self.consultation_room)
        .bind(&self.location)
        .bind(&self.type_label)
        .fetch_one(db)
        .await
    }

    /// Première case de ce type (la plus ancienne).
    pub async fn first_of_kind(
        db: impl PgExecutor<'_>,
        kind: &str,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {SLOT_COLUMNS} FROM dispatch_slots WHERE kind = $1 ORDER BY id LIMIT 1"
        )))
        .bind(kind)
        .fetch_optional(db)
        .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM dispatch_slots WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }

    /// Supprime les interventions et consultations (Tempête).
    pub async fn delete_interventions(db: impl PgExecutor<'_>) -> sqlx::Result<()> {
        sqlx::query(
            "DELETE FROM dispatch_slots WHERE kind IN ('intervention', 'consultation')",
        )
        .execute(db)
        .await
        .map(|_| ())
    }

    /// Vide la case Centrale (Tempête avec suppression des interventions).
    pub async fn clear_central(db: impl PgExecutor<'_>) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE dispatch_slots SET status = NULL, location = NULL, zip_code = NULL, consultation_room = NULL, \
             updated_at = now() WHERE kind = 'centrale'",
        )
        .execute(db)
        .await
        .map(|_| ())
    }

    /// Une intervention affiche-t-elle une de ces clés (lieu ou salle) ?
    pub async fn uses_any(
        db: impl PgExecutor<'_>,
        keys: &[String],
        as_place: bool,
        as_consultation: bool,
    ) -> sqlx::Result<bool> {
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT id FROM dispatch_slots WHERE ($2 AND status = ANY($1)) OR ($3 AND consultation_room = ANY($1)) LIMIT 1",
        )
        .bind(keys)
        .bind(as_place)
        .bind(as_consultation)
        .fetch_optional(db)
        .await?;
        Ok(found.is_some())
    }

    /// Remplace un statut par un autre sur toutes les interventions.
    pub async fn rename_status(
        db: impl PgExecutor<'_>,
        from: &str,
        to: Option<&str>,
    ) -> sqlx::Result<u64> {
        Ok(sqlx::query(
            "UPDATE dispatch_slots SET status = $2, updated_at = now() WHERE status = $1",
        )
        .bind(from)
        .bind(to)
        .execute(db)
        .await?
        .rows_affected())
    }
}

impl SlotWithAssignments {
    pub async fn all(db: &mut PgConnection) -> sqlx::Result<Vec<Self>> {
        let slots = DispatchSlot::all(&mut *db).await?;
        let mut by_slot = DispatchAssignment::all_by_slot(&mut *db).await?;
        Ok(slots
            .into_iter()
            .map(|slot| {
                let assignments = by_slot.remove(&slot.id).unwrap_or_default();
                Self {
                    slot,
                    assignments,
                }
            })
            .collect())
    }

    pub async fn find(db: &mut PgConnection, id: i32) -> sqlx::Result<Option<Self>> {
        let Some(slot) = DispatchSlot::find(&mut *db, id).await? else {
            return Ok(None);
        };
        let assignments = DispatchAssignment::of_slot(&mut *db, id).await?;
        Ok(Some(Self {
            slot,
            assignments,
        }))
    }
}

impl DispatchAssignment {
    /// Quelqu'un est-il dans une case ?
    pub async fn any(db: impl PgExecutor<'_>) -> sqlx::Result<bool> {
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM dispatch_employee_assignments)")
            .fetch_one(db)
            .await
    }

    async fn all_by_slot(
        db: impl PgExecutor<'_>,
    ) -> sqlx::Result<HashMap<i32, Vec<Self>>> {
        let rows: Vec<Self> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ASSIGNMENT_COLUMNS} FROM dispatch_employee_assignments ORDER BY \"order\", id"
        )))
        .fetch_all(db)
        .await?;
        let mut map: HashMap<i32, Vec<Self>> = HashMap::new();
        for row in rows {
            map.entry(row.slot_id).or_default().push(row);
        }
        Ok(map)
    }

    pub async fn of_slot(
        db: impl PgExecutor<'_>,
        slot_id: i32,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ASSIGNMENT_COLUMNS} FROM dispatch_employee_assignments WHERE slot_id = $1 ORDER BY \"order\", id"
        )))
        .bind(slot_id)
        .fetch_all(db)
        .await
    }

    pub async fn of_employee(
        db: impl PgExecutor<'_>,
        employee_id: i32,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ASSIGNMENT_COLUMNS} FROM dispatch_employee_assignments WHERE employee_id = $1"
        )))
        .bind(employee_id)
        .fetch_optional(db)
        .await
    }

    /// Employés de la case, par ordre d'arrivée.
    pub async fn employee_ids_by_arrival(
        db: impl PgExecutor<'_>,
        slot_id: i32,
    ) -> sqlx::Result<Vec<i32>> {
        sqlx::query_scalar(
            "SELECT employee_id FROM dispatch_employee_assignments WHERE slot_id = $1 ORDER BY created_at, id",
        )
        .bind(slot_id)
        .fetch_all(db)
        .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        slot_id: i32,
        employee_id: i32,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO dispatch_employee_assignments (slot_id, employee_id, \"order\", astreinte_fin_from_astreinte, created_at) \
             VALUES ($1, $2, 0, false, now())",
        )
        .bind(slot_id)
        .bind(employee_id)
        .execute(db)
        .await
        .map(|_| ())
    }

    /// Ajoute l'employé en fin de case, au rang qui suit le plus grand (un
    /// plus grand rang de 0 donne 0, comme l'ancienne API).
    pub async fn append(
        db: impl PgExecutor<'_>,
        slot_id: i32,
        employee_id: i32,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO dispatch_employee_assignments (slot_id, employee_id, \"order\", astreinte_fin_from_astreinte, created_at) \
             SELECT $1, $2, COALESCE(NULLIF(max(\"order\"), 0), -1) + 1, false, now() \
             FROM dispatch_employee_assignments WHERE slot_id = $1",
        )
        .bind(slot_id)
        .bind(employee_id)
        .execute(db)
        .await
        .map(|_| ())
    }

    /// Déplace l'affectation vers une autre case (arrivée maintenant).
    pub async fn move_to(
        db: impl PgExecutor<'_>,
        id: i32,
        slot_id: i32,
        from_astreinte: bool,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE dispatch_employee_assignments SET slot_id = $2, \"order\" = 0, created_at = now(), \
             astreinte_fin_from_astreinte = $3 WHERE id = $1",
        )
        .bind(id)
        .bind(slot_id)
        .bind(from_astreinte)
        .execute(db)
        .await
        .map(|_| ())
    }

    pub async fn delete(
        db: impl PgExecutor<'_>,
        slot_id: i32,
        employee_id: i32,
    ) -> sqlx::Result<bool> {
        Ok(sqlx::query(
            "DELETE FROM dispatch_employee_assignments WHERE slot_id = $1 AND employee_id = $2",
        )
        .bind(slot_id)
        .bind(employee_id)
        .execute(db)
        .await?
        .rows_affected()
            > 0)
    }

    pub async fn delete_all(db: impl PgExecutor<'_>) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM dispatch_employee_assignments")
            .execute(db)
            .await
            .map(|_| ())
    }

    pub async fn delete_of_employees(
        db: impl PgExecutor<'_>,
        employee_ids: &[i32],
    ) -> sqlx::Result<()> {
        sqlx::query(
            "DELETE FROM dispatch_employee_assignments WHERE employee_id = ANY($1)",
        )
        .bind(employee_ids)
        .execute(db)
        .await
        .map(|_| ())
    }

    /// Renumérote 0, 1, 2… par ordre d'arrivée.
    pub async fn renumber(db: impl PgExecutor<'_>, slot_id: i32) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE dispatch_employee_assignments AS a SET \"order\" = ranked.position \
             FROM (SELECT id, (row_number() OVER (ORDER BY created_at, id) - 1)::int AS position \
                   FROM dispatch_employee_assignments WHERE slot_id = $1) AS ranked \
             WHERE a.id = ranked.id AND a.\"order\" <> ranked.position",
        )
        .bind(slot_id)
        .execute(db)
        .await
        .map(|_| ())
    }

    /// Employés affectés à une case, quelle qu'elle soit.
    pub async fn assigned_employee_ids(
        db: impl PgExecutor<'_>,
    ) -> sqlx::Result<Vec<i32>> {
        sqlx::query_scalar("SELECT employee_id FROM dispatch_employee_assignments")
            .fetch_all(db)
            .await
    }
}

impl DispatchRadio {
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        let mut radios: Vec<Self> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {RADIO_COLUMNS} FROM dispatch_radios"
        )))
        .fetch_all(db)
        .await?;
        sort_radios(&mut radios);
        Ok(radios)
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {RADIO_COLUMNS} FROM dispatch_radios WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn of_employee(
        db: impl PgExecutor<'_>,
        employee_id: i32,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {RADIO_COLUMNS} FROM dispatch_radios WHERE employee_id = $1 ORDER BY id LIMIT 1"
        )))
        .bind(employee_id)
        .fetch_optional(db)
        .await
    }

    /// Numéro de série d'une autre radio portée par l'employé.
    pub async fn serial_taken(
        db: impl PgExecutor<'_>,
        serial: &str,
        except_id: Option<i32>,
    ) -> sqlx::Result<bool> {
        let found: Option<i32> =
            sqlx::query_scalar("SELECT id FROM dispatch_radios WHERE serial = $1 AND ($2::int IS NULL OR id <> $2) LIMIT 1")
                .bind(serial)
                .bind(except_id)
                .fetch_optional(db)
                .await?;
        Ok(found.is_some())
    }

    pub async fn other_serial_of(
        db: impl PgExecutor<'_>,
        employee_id: i32,
        except_id: i32,
    ) -> sqlx::Result<Option<String>> {
        sqlx::query_scalar(
            "SELECT serial FROM dispatch_radios WHERE employee_id = $1 AND id <> $2 LIMIT 1",
        )
        .bind(employee_id)
        .bind(except_id)
        .fetch_optional(db)
        .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        serial: &str,
        order: i32,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO dispatch_radios (serial, is_on, is_loading, is_direction, \"order\", updated_at) \
             VALUES ($1, false, false, false, $2, now()) RETURNING {RADIO_COLUMNS}"
        )))
        .bind(serial)
        .bind(order)
        .fetch_one(db)
        .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE dispatch_radios SET serial = $2, doctor_id = $3, employee_id = $4, is_on = $5, is_loading = $6, \
             is_direction = $7, \"order\" = $8, updated_at = now() WHERE id = $1 RETURNING {RADIO_COLUMNS}"
        )))
        .bind(self.id)
        .bind(&self.serial)
        .bind(self.doctor_id)
        .bind(self.employee_id)
        .bind(self.is_on)
        .bind(self.is_loading)
        .bind(self.is_direction)
        .bind(self.order)
        .fetch_one(db)
        .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM dispatch_radios WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }

    /// Éteint les radios allumées ou indisponibles (Tempête).
    pub async fn switch_all_off(db: impl PgExecutor<'_>) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE dispatch_radios SET is_on = false, is_loading = false, updated_at = now() \
             WHERE is_on OR is_loading",
        )
        .execute(db)
        .await
        .map(|_| ())
    }

    /// Éteint la radio portée par l'employé.
    pub async fn switch_off_of_employee(
        db: impl PgExecutor<'_>,
        employee_id: i32,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE dispatch_radios SET is_on = false, is_loading = false, updated_at = now() \
             WHERE id = (SELECT id FROM dispatch_radios WHERE employee_id = $1 ORDER BY id LIMIT 1) \
             AND (is_on OR is_loading)",
        )
        .bind(employee_id)
        .execute(db)
        .await
        .map(|_| ())
    }

    /// Retire les radios des employés (désactivés ou supprimés).
    pub async fn release_employees(
        db: impl PgExecutor<'_>,
        employee_ids: &[i32],
    ) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE dispatch_radios SET employee_id = NULL, is_on = false, is_loading = false, updated_at = now() \
             WHERE employee_id = ANY($1)",
        )
        .bind(employee_ids)
        .execute(db)
        .await
        .map(|_| ())
    }
}

/// Ordre par numéro de série, sans tenir compte de la casse.
pub fn sort_radios(radios: &mut [DispatchRadio]) {
    radios.sort_by(|a, b| {
        (casefold(&a.serial), &a.serial, a.id).cmp(&(
            casefold(&b.serial),
            &b.serial,
            b.id,
        ))
    });
}

/// Numéro affiché sur le Dispatch : les 2 premiers caractères, le reste en X.
pub fn mask_serial(serial: &str) -> String {
    let count = serial.chars().count();
    let head: String = serial.chars().take(2).collect();
    head + &"X".repeat(count.saturating_sub(2))
}

impl DispatchState {
    /// Ligne unique `id = 1`, créée au besoin avec les valeurs par défaut.
    pub async fn get(db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "WITH created AS (\
                INSERT INTO dispatch_state (id, hospital_status, lses_status, safd_status, radio_codes, updated_at) \
                VALUES (1, 'ouvert', 'ferme', 'disponible', '', now()) ON CONFLICT (id) DO NOTHING RETURNING {STATE_COLUMNS}) \
             SELECT {STATE_COLUMNS} FROM created UNION ALL SELECT {STATE_COLUMNS} FROM dispatch_state WHERE id = 1 LIMIT 1"
        )))
        .fetch_one(db)
        .await
    }

    /// Comme `get`, en bloquant la ligne jusqu'à la fin de la transaction.
    pub async fn get_for_update(db: &mut PgConnection) -> sqlx::Result<Self> {
        Self::get(&mut *db).await?;
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {STATE_COLUMNS} FROM dispatch_state WHERE id = 1 FOR UPDATE"
        )))
        .fetch_one(db)
        .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO dispatch_state (id, hospital_status, lses_status, safd_status, freq_bces, freq_shared, radio_codes, lses_central, updated_at) \
             VALUES (1, $1, $2, $3, $4, $5, $6, $7, now()) \
             ON CONFLICT (id) DO UPDATE SET hospital_status = $1, lses_status = $2, safd_status = $3, \
             freq_bces = $4, freq_shared = $5, radio_codes = $6, lses_central = $7, updated_at = now() RETURNING {STATE_COLUMNS}"
        )))
        .bind(&self.hospital_status)
        .bind(&self.lses_status)
        .bind(&self.safd_status)
        .bind(&self.freq_bces)
        .bind(&self.freq_shared)
        .bind(&self.radio_codes)
        .bind(&self.lses_central)
        .fetch_one(db)
        .await
    }

    /// Note l'heure et l'entreprise de la répa flotte (ligne créée au besoin).
    pub async fn mark_fleet_repaired(
        db: &mut PgConnection,
        company: &str,
    ) -> sqlx::Result<()> {
        Self::get(&mut *db).await?;
        sqlx::query(
            "UPDATE dispatch_state SET fleet_repaired_at = now(), fleet_repaired_company = $1, updated_at = now() WHERE id = 1",
        )
        .bind(company)
        .execute(db)
        .await
        .map(|_| ())
    }

    /// Recale la pastille du Dispatch sur la répa la plus récente de
    /// l'historique (ou l'efface s'il est vide), après une suppression.
    pub async fn sync_fleet_repaired(db: &mut PgConnection) -> sqlx::Result<()> {
        Self::get(&mut *db).await?;
        sqlx::query(
            "UPDATE dispatch_state SET \
               fleet_repaired_at = latest.repaired_at, \
               fleet_repaired_company = latest.company_name, \
               updated_at = now() \
             FROM (SELECT NULL::int AS id) AS anchor \
             LEFT JOIN LATERAL ( \
               SELECT repaired_at, company_name FROM fleet_repairs \
               ORDER BY repaired_at DESC, id DESC LIMIT 1 \
             ) AS latest ON TRUE \
             WHERE dispatch_state.id = 1",
        )
        .execute(db)
        .await
        .map(|_| ())
    }

    /// Fréquence actuelle (« radio » : BCES, « shared » : commune).
    pub fn frequency(&self, kind: &str) -> Option<&String> {
        match kind {
            "radio" => self.freq_bces.as_ref(),
            _ => self.freq_shared.as_ref(),
        }
    }

    pub fn set_frequency(&mut self, kind: &str, value: Option<i64>) {
        let value = value.map(|v| v.to_string());
        match kind {
            "radio" => self.freq_bces = value,
            _ => self.freq_shared = value,
        }
    }
}

/// Prise de note centrale (ligne unique `id = 1`).
pub struct DispatchNote;

impl DispatchNote {
    pub async fn content(db: impl PgExecutor<'_>) -> sqlx::Result<String> {
        Ok(sqlx::query_scalar("SELECT content FROM dispatch_notes WHERE id = 1")
            .fetch_optional(db)
            .await?
            .unwrap_or_default())
    }

    pub async fn set(db: impl PgExecutor<'_>, content: &str) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO dispatch_notes (id, content, updated_at) VALUES (1, $1, now()) \
             ON CONFLICT (id) DO UPDATE SET content = $1, updated_at = now()",
        )
        .bind(content)
        .execute(db)
        .await
        .map(|_| ())
    }
}

/// Première personne de la case Centrale : (prénom, nom, téléphone).
pub async fn first_central_employee(
    db: impl PgExecutor<'_>,
) -> sqlx::Result<Option<(String, String, Option<String>)>> {
    sqlx::query_as(
        "SELECT e.first_name, e.last_name, e.phone FROM employees e \
         JOIN dispatch_employee_assignments a ON a.employee_id = e.id \
         JOIN dispatch_slots s ON s.id = a.slot_id \
         WHERE s.kind = 'centrale' ORDER BY a.\"order\" ASC, a.created_at ASC LIMIT 1",
    )
    .fetch_optional(db)
    .await
}

/// Grades des personnes affectées (employés actifs) :
/// (grade_id, nom, niveau, message Google Sheets activé).
pub async fn assigned_grades(
    db: impl PgExecutor<'_>,
) -> sqlx::Result<Vec<(Option<i32>, Option<String>, Option<i32>, Option<bool>)>> {
    sqlx::query_as(
        "SELECT e.grade_id, g.name, g.level, g.google_sheets_info_enabled FROM employees e \
         JOIN dispatch_employee_assignments a ON a.employee_id = e.id \
         LEFT JOIN grades g ON g.id = e.grade_id WHERE e.is_active",
    )
    .fetch_all(db)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serials_are_masked() {
        assert_eq!(mask_serial("AB1234"), "ABXXXX");
        assert_eq!(mask_serial("A"), "A");
        assert_eq!(mask_serial(""), "");
        assert_eq!(mask_serial("ÉÀ12"), "ÉÀXX");
    }

    #[test]
    fn radios_sort_case_insensitively() {
        let radio = |id, serial: &str| DispatchRadio {
            id,
            serial: serial.into(),
            doctor_id: None,
            employee_id: None,
            is_on: false,
            is_loading: false,
            is_direction: false,
            order: 0,
            updated_at: Utc::now(),
        };
        let mut radios = vec![radio(1, "b2"), radio(2, "B1"), radio(3, "a9")];
        sort_radios(&mut radios);
        assert_eq!(radios.iter().map(|r| r.id).collect::<Vec<_>>(), vec![3, 2, 1]);
    }
}

//! Flotte : catalogue des véhicules, emplacements de stationnement et lignes
//! de l'encart « Flotte de véhicules » du Dispatch.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgExecutor};

#[derive(Clone, Debug, FromRow)]
pub struct Vehicle {
    pub id: i32,
    pub name: String,
    pub plate: Option<String>,
    pub model: Option<String>,
}

#[derive(Clone, Debug, FromRow)]
pub struct ParkingSpot {
    pub id: i32,
    pub name: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct FleetEntry {
    pub id: i32,
    pub vehicle_id: Option<i32>,
    pub location: String,
    pub note: String,
    pub order: i32,
}

const FLEET_COLUMNS: &str = "id, vehicle_id, location, note, \"order\"";

fn casefold(value: &str) -> String {
    value.to_lowercase()
}

impl Vehicle {
    /// Par nom, plaque puis id (ordre du snapshot du Dispatch).
    pub async fn all_by_name(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT id, name, plate, model FROM vehicles ORDER BY name, plate, id",
        )
        .fetch_all(db)
        .await
    }

    /// Par modèle puis plaque (A → Z) ; sans modèle ou sans plaque en dernier.
    pub async fn all_by_model(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        let mut vehicles: Vec<Self> =
            sqlx::query_as("SELECT id, name, plate, model FROM vehicles")
                .fetch_all(db)
                .await?;
        vehicles.sort_by_key(|v| {
            (
                v.model.is_none(),
                casefold(v.model.as_deref().unwrap_or("")),
                v.plate.is_none(),
                casefold(v.plate.as_deref().unwrap_or("")),
                casefold(&v.name),
                v.id,
            )
        });
        Ok(vehicles)
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as("SELECT id, name, plate, model FROM vehicles WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await
    }

    pub async fn plate_taken(
        db: impl PgExecutor<'_>,
        plate: &str,
        except_id: Option<i32>,
    ) -> sqlx::Result<bool> {
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT id FROM vehicles WHERE upper(plate) = upper($1) AND ($2::int IS NULL OR id <> $2) LIMIT 1",
        )
        .bind(plate)
        .bind(except_id)
        .fetch_optional(db)
        .await?;
        Ok(found.is_some())
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        name: &str,
        plate: Option<&str>,
        model: Option<&str>,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(
            "INSERT INTO vehicles (name, plate, model, created_at, updated_at) VALUES ($1, $2, $3, now(), now()) \
             RETURNING id, name, plate, model",
        )
        .bind(name)
        .bind(plate)
        .bind(model)
        .fetch_one(db)
        .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(
            "UPDATE vehicles SET name = $2, plate = $3, model = $4, updated_at = now() WHERE id = $1 \
             RETURNING id, name, plate, model",
        )
        .bind(self.id)
        .bind(&self.name)
        .bind(&self.plate)
        .bind(&self.model)
        .fetch_one(db)
        .await
    }

    pub async fn delete_many(db: impl PgExecutor<'_>, ids: &[i32]) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM vehicles WHERE id = ANY($1)")
            .bind(ids)
            .execute(db)
            .await
            .map(|_| ())
    }
}

impl ParkingSpot {
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as("SELECT id, name FROM parking_spots ORDER BY name")
            .fetch_all(db)
            .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as("SELECT id, name FROM parking_spots WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await
    }

    pub async fn name_taken(
        db: impl PgExecutor<'_>,
        name: &str,
        except_id: Option<i32>,
    ) -> sqlx::Result<bool> {
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT id FROM parking_spots WHERE lower(name) = lower($1) AND ($2::int IS NULL OR id <> $2) LIMIT 1",
        )
        .bind(name)
        .bind(except_id)
        .fetch_optional(db)
        .await?;
        Ok(found.is_some())
    }

    pub async fn insert(db: impl PgExecutor<'_>, name: &str) -> sqlx::Result<Self> {
        sqlx::query_as(
            "INSERT INTO parking_spots (name, created_at) VALUES ($1, now()) RETURNING id, name",
        )
        .bind(name)
        .fetch_one(db)
        .await
    }

    pub async fn rename(
        db: impl PgExecutor<'_>,
        id: i32,
        name: &str,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(
            "UPDATE parking_spots SET name = $2 WHERE id = $1 RETURNING id, name",
        )
        .bind(id)
        .bind(name)
        .fetch_one(db)
        .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM parking_spots WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }
}

impl FleetEntry {
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {FLEET_COLUMNS} FROM dispatch_fleet_entries ORDER BY \"order\", id"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {FLEET_COLUMNS} FROM dispatch_fleet_entries WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    /// Nouvelle ligne vide, à la fin.
    pub async fn append(db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO dispatch_fleet_entries (location, note, \"order\", created_at, updated_at) \
             VALUES ('', '', COALESCE((SELECT max(\"order\") + 1 FROM dispatch_fleet_entries), 0), now(), now()) \
             RETURNING {FLEET_COLUMNS}"
        )))
        .fetch_one(db)
        .await
    }

    pub async fn vehicle_used_elsewhere(
        db: impl PgExecutor<'_>,
        vehicle_id: i32,
        except_id: i32,
    ) -> sqlx::Result<bool> {
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT id FROM dispatch_fleet_entries WHERE vehicle_id = $1 AND id <> $2 LIMIT 1",
        )
        .bind(vehicle_id)
        .bind(except_id)
        .fetch_optional(db)
        .await?;
        Ok(found.is_some())
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE dispatch_fleet_entries SET vehicle_id = $2, location = $3, note = $4, updated_at = now() \
             WHERE id = $1 RETURNING {FLEET_COLUMNS}"
        )))
        .bind(self.id)
        .bind(self.vehicle_id)
        .bind(&self.location)
        .bind(&self.note)
        .fetch_one(db)
        .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM dispatch_fleet_entries WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }

    /// Vide la flotte du Dispatch ; renvoie le nombre de lignes supprimées.
    pub async fn delete_all(db: impl PgExecutor<'_>) -> sqlx::Result<u64> {
        sqlx::query("DELETE FROM dispatch_fleet_entries")
            .execute(db)
            .await
            .map(|result| result.rows_affected())
    }

    /// Retire les véhicules des lignes (véhicules supprimés).
    pub async fn clear_vehicles(
        db: impl PgExecutor<'_>,
        vehicle_ids: &[i32],
    ) -> sqlx::Result<()> {
        sqlx::query("UPDATE dispatch_fleet_entries SET vehicle_id = NULL, updated_at = now() WHERE vehicle_id = ANY($1)")
            .bind(vehicle_ids)
            .execute(db)
            .await
            .map(|_| ())
    }
}

/// Répa flotte faite par une entreprise (historique de la page Stock).
#[derive(Clone, Debug, FromRow)]
pub struct FleetRepair {
    pub id: i32,
    pub company_id: Option<i32>,
    pub company_name: String,
    pub repaired_by: String,
    pub removed_entries: i32,
    pub repaired_at: DateTime<Utc>,
}

const REPAIR_COLUMNS: &str =
    "id, company_id, company_name, repaired_by, removed_entries, repaired_at";

impl FleetRepair {
    /// Dernières répas, la plus récente d'abord.
    pub async fn latest(db: impl PgExecutor<'_>, limit: i64) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {REPAIR_COLUMNS} FROM fleet_repairs ORDER BY repaired_at DESC, id DESC LIMIT $1"
        )))
        .bind(limit)
        .fetch_all(db)
        .await
    }

    /// Supprime une répa de l'historique ; `false` si elle n'existe pas.
    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<bool> {
        Ok(sqlx::query("DELETE FROM fleet_repairs WHERE id = $1")
            .bind(id)
            .execute(db)
            .await?
            .rows_affected()
            > 0)
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        company_id: i32,
        company_name: &str,
        repaired_by: &str,
        removed_entries: i32,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO fleet_repairs (company_id, company_name, repaired_by, removed_entries, repaired_at) \
             VALUES ($1, $2, $3, $4, now()) RETURNING {REPAIR_COLUMNS}"
        )))
        .bind(company_id)
        .bind(company_name)
        .bind(repaired_by)
        .bind(removed_entries)
        .fetch_one(db)
        .await
    }
}

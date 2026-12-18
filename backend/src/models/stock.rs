//! Stock du BCES : articles, emplacements, entreprises, commandes et poches de sang.

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{FromRow, PgConnection, PgExecutor};

/// Emplacements et capacités par défaut (Frigo 2 250 kg, Placard 4 000 kg).
pub const DEFAULT_LOCATIONS: [(&str, f64); 3] =
    [("frigo", 2250.0), ("placard", 4000.0), ("sang", 0.0)];

#[derive(Clone, Debug, FromRow)]
pub struct StockLocation {
    pub key: String,
    pub capacity_kg: f64,
    pub updated_at: Option<DateTime<Utc>>,
    pub updated_by: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct BloodBagBatch {
    pub id: i32,
    pub expires_on: NaiveDate,
    pub quantity: i32,
}

#[derive(Clone, Debug, FromRow)]
pub struct StockCompany {
    pub id: i32,
    pub name: String,
    pub logo_url: String,
    pub orderable: bool,
    /// Peut faire la répa flotte (sans prix).
    pub fleet_repair: bool,
}

#[derive(Clone, Debug, FromRow)]
pub struct StockPriceGroup {
    pub id: i32,
    pub name: String,
    pub threshold: i32,
}

#[derive(Clone, Debug, PartialEq, FromRow)]
pub struct StockItem {
    pub id: i32,
    pub location: String,
    pub position: i32,
    pub name: String,
    pub emoji: String,
    pub image_url: String,
    pub unit_price: f64,
    pub unit_weight: f64,
    pub base_stock: i32,
    pub current_stock: i32,
    pub out_of_stock: bool,
    pub is_blood: bool,
    pub price_group_id: Option<i32>,
    pub bulk_price: f64,
    pub day_price: f64,
    /// Jours ISO séparés par des virgules (`1,5`).
    pub day_price_days: String,
    pub updated_at: DateTime<Utc>,
    /// Entreprises qui le vendent, par nom.
    pub company_ids: Vec<i32>,
}

#[derive(Clone, Debug, FromRow)]
pub struct BloodBagSettings {
    pub window_start: Option<NaiveDate>,
    pub destroyer_company_id: Option<i32>,
    pub price_per_bag: f64,
    pub donation_threshold: i32,
}

#[derive(Clone, Debug, FromRow)]
pub struct BloodBagDestruction {
    pub id: i32,
    pub company_id: Option<i32>,
    pub company_name: String,
    pub quantity: i32,
    pub unit_price: f64,
    pub destroyed_by: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, FromRow)]
pub struct StockOrder {
    pub id: i32,
    pub company_id: Option<i32>,
    pub company_name: String,
    pub ordered_by: String,
    pub status: String,
    /// Lignes en JSON.
    pub lines: String,
    pub total_price: f64,
    pub total_weight: f64,
    pub created_at: DateTime<Utc>,
    /// Stock mis à jour avec cette commande (vide : commande d'avant la mise à jour en un clic).
    pub applied_at: Option<DateTime<Utc>>,
    pub applied_by: Option<String>,
}

const ITEM_COLUMNS: &str = "i.id, i.location, i.position, i.name, i.emoji, i.image_url, i.unit_price, i.unit_weight, \
    i.base_stock, i.current_stock, i.out_of_stock, i.is_blood, i.price_group_id, i.bulk_price, i.day_price, \
    i.day_price_days, i.updated_at, COALESCE((SELECT array_agg(c.id ORDER BY c.name) FROM stock_item_companies ic \
    JOIN stock_companies c ON c.id = ic.company_id WHERE ic.item_id = i.id), '{}') AS company_ids";

impl StockLocation {
    pub async fn find(db: impl PgExecutor<'_>, key: &str) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(
            "SELECT key, capacity_kg, updated_at, updated_by FROM stock_locations WHERE key = $1",
        )
        .bind(key)
        .fetch_optional(db)
        .await
    }

    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT key, capacity_kg, updated_at, updated_by FROM stock_locations ORDER BY key",
        )
        .fetch_all(db)
        .await
    }

    /// Crée les emplacements manquants ; les renvoie dans l'ordre par défaut.
    pub async fn ensure_defaults(db: &mut PgConnection) -> sqlx::Result<Vec<Self>> {
        for (key, capacity) in DEFAULT_LOCATIONS {
            sqlx::query(
                "INSERT INTO stock_locations (key, capacity_kg, updated_by) VALUES ($1, $2, '') ON CONFLICT (key) DO NOTHING",
            )
            .bind(key)
            .bind(capacity)
            .execute(&mut *db)
            .await?;
        }
        let all = Self::all(&mut *db).await?;
        Ok(DEFAULT_LOCATIONS
            .iter()
            .filter_map(|(key, _)| all.iter().find(|l| l.key == *key).cloned())
            .collect())
    }

    pub async fn touch(db: impl PgExecutor<'_>, key: &str, by: &str) -> sqlx::Result<()> {
        sqlx::query("UPDATE stock_locations SET updated_at = now(), updated_by = $2 WHERE key = $1")
            .bind(key)
            .bind(by)
            .execute(db)
            .await
            .map(|_| ())
    }

    pub async fn set_capacity(
        db: impl PgExecutor<'_>,
        key: &str,
        capacity: f64,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(
            "UPDATE stock_locations SET capacity_kg = $2 WHERE key = $1 RETURNING key, capacity_kg, updated_at, updated_by",
        )
        .bind(key)
        .bind(capacity)
        .fetch_optional(db)
        .await
    }
}

impl BloodBagBatch {
    /// Lots non périmés au jour donné, avec des poches, par date.
    pub async fn usable_from(
        db: impl PgExecutor<'_>,
        today: NaiveDate,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT id, expires_on, quantity FROM blood_bag_batches \
             WHERE expires_on >= $1 AND quantity > 0 ORDER BY expires_on",
        )
        .bind(today)
        .fetch_all(db)
        .await
    }

    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT id, expires_on, quantity FROM blood_bag_batches ORDER BY expires_on",
        )
        .fetch_all(db)
        .await
    }

    /// Lots périmés (avant ce jour), les plus anciens d'abord.
    pub async fn expired(
        db: impl PgExecutor<'_>,
        today: NaiveDate,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as("SELECT id, expires_on, quantity FROM blood_bag_batches WHERE expires_on < $1 ORDER BY expires_on")
            .bind(today)
            .fetch_all(db)
            .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(
            "SELECT id, expires_on, quantity FROM blood_bag_batches WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn on_date(
        db: impl PgExecutor<'_>,
        expires_on: NaiveDate,
        except: Option<i32>,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(
            "SELECT id, expires_on, quantity FROM blood_bag_batches \
             WHERE expires_on = $1 AND ($2::int IS NULL OR id <> $2) ORDER BY id LIMIT 1",
        )
        .bind(expires_on)
        .bind(except)
        .fetch_optional(db)
        .await
    }

    /// Total des poches (périmées comprises).
    pub async fn total(db: impl PgExecutor<'_>) -> sqlx::Result<i64> {
        sqlx::query_scalar(
            "SELECT COALESCE(sum(quantity), 0)::bigint FROM blood_bag_batches",
        )
        .fetch_one(db)
        .await
    }

    /// Poches encore en stock avant cette date.
    pub async fn total_before(
        db: impl PgExecutor<'_>,
        date: NaiveDate,
    ) -> sqlx::Result<i64> {
        sqlx::query_scalar(
            "SELECT COALESCE(sum(quantity), 0)::bigint FROM blood_bag_batches WHERE expires_on < $1 AND quantity > 0",
        )
        .bind(date)
        .fetch_one(db)
        .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        expires_on: NaiveDate,
        quantity: i32,
    ) -> sqlx::Result<Self> {
        sqlx::query_as("INSERT INTO blood_bag_batches (expires_on, quantity) VALUES ($1, $2) RETURNING id, expires_on, quantity")
            .bind(expires_on)
            .bind(quantity)
            .fetch_one(db)
            .await
    }

    pub async fn update(
        db: impl PgExecutor<'_>,
        id: i32,
        expires_on: NaiveDate,
        quantity: i32,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(
            "UPDATE blood_bag_batches SET expires_on = $2, quantity = $3 WHERE id = $1 RETURNING id, expires_on, quantity",
        )
        .bind(id)
        .bind(expires_on)
        .bind(quantity)
        .fetch_one(db)
        .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM blood_bag_batches WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }
}

impl StockCompany {
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT id, name, logo_url, orderable, fleet_repair FROM stock_companies ORDER BY name",
        )
        .fetch_all(db)
        .await
    }

    /// Entreprises qui peuvent faire la répa flotte, par nom.
    pub async fn fleet_repairers(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(
            "SELECT id, name, logo_url, orderable, fleet_repair FROM stock_companies WHERE fleet_repair ORDER BY name",
        )
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(
            "SELECT id, name, logo_url, orderable, fleet_repair FROM stock_companies WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn by_name(
        db: impl PgExecutor<'_>,
        name: &str,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as("SELECT id, name, logo_url, orderable, fleet_repair FROM stock_companies WHERE lower(name) = lower($1) LIMIT 1")
            .bind(name)
            .fetch_optional(db)
            .await
    }

    /// Nombre d'entreprises existantes parmi ces identifiants.
    pub async fn count_ids(db: impl PgExecutor<'_>, ids: &[i32]) -> sqlx::Result<i64> {
        sqlx::query_scalar("SELECT count(*) FROM stock_companies WHERE id = ANY($1)")
            .bind(ids)
            .fetch_one(db)
            .await
    }

    pub async fn name_taken(
        db: impl PgExecutor<'_>,
        name: &str,
        except: Option<i32>,
    ) -> sqlx::Result<bool> {
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT id FROM stock_companies WHERE lower(name) = lower($1) AND ($2::int IS NULL OR id <> $2) LIMIT 1",
        )
        .bind(name)
        .bind(except)
        .fetch_optional(db)
        .await?;
        Ok(found.is_some())
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        name: &str,
        logo_url: &str,
        orderable: bool,
        fleet_repair: bool,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(
            "INSERT INTO stock_companies (name, logo_url, orderable, fleet_repair, created_at) VALUES ($1, $2, $3, $4, now()) \
             RETURNING id, name, logo_url, orderable, fleet_repair",
        )
        .bind(name)
        .bind(logo_url)
        .bind(orderable)
        .bind(fleet_repair)
        .fetch_one(db)
        .await
    }

    pub async fn update(
        db: impl PgExecutor<'_>,
        id: i32,
        name: &str,
        logo_url: &str,
        orderable: bool,
        fleet_repair: bool,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(
            "UPDATE stock_companies SET name = $2, logo_url = $3, orderable = $4, fleet_repair = $5 WHERE id = $1 \
             RETURNING id, name, logo_url, orderable, fleet_repair",
        )
        .bind(id)
        .bind(name)
        .bind(logo_url)
        .bind(orderable)
        .bind(fleet_repair)
        .fetch_one(db)
        .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM stock_companies WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }
}

impl StockPriceGroup {
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as("SELECT id, name, threshold FROM stock_price_groups ORDER BY name")
            .fetch_all(db)
            .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as("SELECT id, name, threshold FROM stock_price_groups WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await
    }

    pub async fn name_taken(
        db: impl PgExecutor<'_>,
        name: &str,
        except: Option<i32>,
    ) -> sqlx::Result<bool> {
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT id FROM stock_price_groups WHERE lower(name) = lower($1) AND ($2::int IS NULL OR id <> $2) LIMIT 1",
        )
        .bind(name)
        .bind(except)
        .fetch_optional(db)
        .await?;
        Ok(found.is_some())
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        name: &str,
        threshold: i32,
    ) -> sqlx::Result<Self> {
        sqlx::query_as("INSERT INTO stock_price_groups (name, threshold) VALUES ($1, $2) RETURNING id, name, threshold")
            .bind(name)
            .bind(threshold)
            .fetch_one(db)
            .await
    }

    pub async fn update(
        db: impl PgExecutor<'_>,
        id: i32,
        name: &str,
        threshold: i32,
    ) -> sqlx::Result<Self> {
        sqlx::query_as("UPDATE stock_price_groups SET name = $2, threshold = $3 WHERE id = $1 RETURNING id, name, threshold")
            .bind(id)
            .bind(name)
            .bind(threshold)
            .fetch_one(db)
            .await
    }

    /// Supprime le groupe ; ses articles n'ont plus de prix de gros groupé.
    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query(
            "WITH items AS (UPDATE stock_items SET price_group_id = NULL, updated_at = now() WHERE price_group_id = $1) \
             DELETE FROM stock_price_groups WHERE id = $1",
        )
        .bind(id)
        .execute(db)
        .await
        .map(|_| ())
    }
}

impl StockItem {
    /// Par emplacement, place, puis nom.
    pub async fn all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ITEM_COLUMNS} FROM stock_items i ORDER BY i.location, i.position, i.name"
        )))
        .fetch_all(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ITEM_COLUMNS} FROM stock_items i WHERE i.id = $1"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    pub async fn blood(db: impl PgExecutor<'_>) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ITEM_COLUMNS} FROM stock_items i WHERE i.is_blood IS TRUE ORDER BY i.id LIMIT 1"
        )))
        .fetch_optional(db)
        .await
    }

    /// Premier article dont le nom (sans casse) est l'un de `names`.
    pub async fn named(
        db: impl PgExecutor<'_>,
        names: &[String],
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ITEM_COLUMNS} FROM stock_items i WHERE lower(i.name) = ANY($1) ORDER BY i.id LIMIT 1"
        )))
        .bind(names)
        .fetch_optional(db)
        .await
    }

    /// Articles d'un emplacement (hors « Perfusion sanguine »), dans l'ordre.
    pub async fn of_location(
        db: impl PgExecutor<'_>,
        location: &str,
    ) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ITEM_COLUMNS} FROM stock_items i WHERE i.location = $1 AND i.is_blood IS FALSE \
             ORDER BY i.position, i.name"
        )))
        .bind(location)
        .fetch_all(db)
        .await
    }

    /// Enregistre un nouvel article (`id`, `updated_at`, `company_ids` ignorés).
    pub async fn insert(db: impl PgExecutor<'_>, item: &Self) -> sqlx::Result<i32> {
        sqlx::query_scalar(
            "INSERT INTO stock_items (location, position, name, emoji, image_url, unit_price, unit_weight, base_stock, \
             current_stock, out_of_stock, is_blood, price_group_id, bulk_price, day_price, day_price_days, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, now()) RETURNING id",
        )
        .bind(&item.location)
        .bind(item.position)
        .bind(&item.name)
        .bind(&item.emoji)
        .bind(&item.image_url)
        .bind(item.unit_price)
        .bind(item.unit_weight)
        .bind(item.base_stock)
        .bind(item.current_stock)
        .bind(item.out_of_stock)
        .bind(item.is_blood)
        .bind(item.price_group_id)
        .bind(item.bulk_price)
        .bind(item.day_price)
        .bind(&item.day_price_days)
        .fetch_one(db)
        .await
    }

    /// Enregistre les colonnes de l'article ; la date de modification ne bouge
    /// que si une valeur change.
    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE stock_items SET location = $2, position = $3, name = $4, emoji = $5, image_url = $6, \
             unit_price = $7, unit_weight = $8, base_stock = $9, current_stock = $10, out_of_stock = $11, \
             is_blood = $12, price_group_id = $13, bulk_price = $14, day_price = $15, day_price_days = $16, \
             updated_at = now() WHERE id = $1 AND (location, position, name, emoji, image_url, unit_price, unit_weight, \
             base_stock, current_stock, out_of_stock, is_blood, price_group_id, bulk_price, day_price, day_price_days) \
             IS DISTINCT FROM ($2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
        )
        .bind(self.id)
        .bind(&self.location)
        .bind(self.position)
        .bind(&self.name)
        .bind(&self.emoji)
        .bind(&self.image_url)
        .bind(self.unit_price)
        .bind(self.unit_weight)
        .bind(self.base_stock)
        .bind(self.current_stock)
        .bind(self.out_of_stock)
        .bind(self.is_blood)
        .bind(self.price_group_id)
        .bind(self.bulk_price)
        .bind(self.day_price)
        .bind(&self.day_price_days)
        .execute(db)
        .await
        .map(|_| ())
    }

    /// Remplace les entreprises qui vendent l'article.
    pub async fn set_companies(
        db: &mut PgConnection,
        id: i32,
        company_ids: &[i32],
    ) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM stock_item_companies WHERE item_id = $1")
            .bind(id)
            .execute(&mut *db)
            .await?;
        sqlx::query(
            "INSERT INTO stock_item_companies (item_id, company_id) SELECT $1, unnest($2::int[]) ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(company_ids)
        .execute(&mut *db)
        .await
        .map(|_| ())
    }

    /// Place l'article (date de modification touchée seulement s'il bouge).
    pub async fn set_position(
        db: impl PgExecutor<'_>,
        id: i32,
        position: i32,
    ) -> sqlx::Result<()> {
        sqlx::query("UPDATE stock_items SET position = $2, updated_at = now() WHERE id = $1 AND position <> $2")
            .bind(id)
            .bind(position)
            .execute(db)
            .await
            .map(|_| ())
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<()> {
        sqlx::query("DELETE FROM stock_items WHERE id = $1")
            .bind(id)
            .execute(db)
            .await
            .map(|_| ())
    }
}

impl BloodBagSettings {
    /// Ligne unique `id = 1`, créée au besoin (100 € la poche, seuil 140).
    pub async fn get(db: &mut PgConnection) -> sqlx::Result<Self> {
        sqlx::query(
            "INSERT INTO blood_bag_settings (id, price_per_bag, donation_threshold) VALUES (1, 100, 140) \
             ON CONFLICT (id) DO NOTHING",
        )
        .execute(&mut *db)
        .await?;
        sqlx::query_as(
            "SELECT window_start, destroyer_company_id, price_per_bag, donation_threshold FROM blood_bag_settings WHERE id = 1",
        )
        .fetch_one(&mut *db)
        .await
    }

    pub async fn save(&self, db: impl PgExecutor<'_>) -> sqlx::Result<()> {
        sqlx::query(
            "UPDATE blood_bag_settings SET window_start = $1, destroyer_company_id = $2, price_per_bag = $3, \
             donation_threshold = $4 WHERE id = 1",
        )
        .bind(self.window_start)
        .bind(self.destroyer_company_id)
        .bind(self.price_per_bag)
        .bind(self.donation_threshold)
        .execute(db)
        .await
        .map(|_| ())
    }
}

const DESTRUCTION_COLUMNS: &str = "id, company_id, company_name, quantity, unit_price, destroyed_by, status, created_at";

impl BloodBagDestruction {
    pub async fn latest(db: impl PgExecutor<'_>, limit: i64) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {DESTRUCTION_COLUMNS} FROM blood_bag_destructions ORDER BY created_at DESC LIMIT $1"
        )))
        .bind(limit)
        .fetch_all(db)
        .await
    }

    pub async fn insert(
        db: impl PgExecutor<'_>,
        company: &StockCompany,
        quantity: i32,
        unit_price: f64,
        by: &str,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO blood_bag_destructions (company_id, company_name, quantity, unit_price, destroyed_by, status, created_at) \
             VALUES ($1, $2, $3, $4, $5, 'pending', now()) RETURNING {DESTRUCTION_COLUMNS}"
        )))
        .bind(company.id)
        .bind(&company.name)
        .bind(quantity)
        .bind(unit_price)
        .bind(by)
        .fetch_one(db)
        .await
    }

    pub async fn set_status(
        db: impl PgExecutor<'_>,
        id: i32,
        status: &str,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE blood_bag_destructions SET status = $2 WHERE id = $1 RETURNING {DESTRUCTION_COLUMNS}"
        )))
        .bind(id)
        .bind(status)
        .fetch_optional(db)
        .await
    }

    /// `true` si la ligne existait.
    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<bool> {
        Ok(sqlx::query("DELETE FROM blood_bag_destructions WHERE id = $1")
            .bind(id)
            .execute(db)
            .await?
            .rows_affected()
            > 0)
    }
}

const ORDER_COLUMNS: &str = "id, company_id, company_name, ordered_by, status, lines, total_price, total_weight, created_at, applied_at, applied_by";

impl StockOrder {
    pub async fn latest(db: impl PgExecutor<'_>, limit: i64) -> sqlx::Result<Vec<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ORDER_COLUMNS} FROM stock_company_orders ORDER BY created_at DESC LIMIT $1"
        )))
        .bind(limit)
        .fetch_all(db)
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn insert(
        db: impl PgExecutor<'_>,
        company: &StockCompany,
        ordered_by: &str,
        lines: &str,
        total_price: f64,
        total_weight: f64,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO stock_company_orders (company_id, company_name, ordered_by, status, lines, total_price, total_weight, created_at) \
             VALUES ($1, $2, $3, 'pending', $4, $5, $6, now()) RETURNING {ORDER_COLUMNS}"
        )))
        .bind(company.id)
        .bind(&company.name)
        .bind(ordered_by)
        .bind(lines)
        .bind(total_price)
        .bind(total_weight)
        .fetch_one(db)
        .await
    }

    pub async fn set_status(
        db: impl PgExecutor<'_>,
        id: i32,
        status: &str,
    ) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE stock_company_orders SET status = $2 WHERE id = $1 RETURNING {ORDER_COLUMNS}"
        )))
        .bind(id)
        .bind(status)
        .fetch_optional(db)
        .await
    }

    pub async fn find(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {ORDER_COLUMNS} FROM stock_company_orders WHERE id = $1 FOR UPDATE"
        )))
        .bind(id)
        .fetch_optional(db)
        .await
    }

    /// Note que le stock a été mis à jour avec la commande.
    pub async fn mark_applied(
        db: impl PgExecutor<'_>,
        id: i32,
        applied_by: &str,
    ) -> sqlx::Result<Self> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE stock_company_orders SET applied_at = now(), applied_by = $2 WHERE id = $1 RETURNING {ORDER_COLUMNS}"
        )))
        .bind(id)
        .bind(applied_by)
        .fetch_one(db)
        .await
    }

    pub async fn delete(db: impl PgExecutor<'_>, id: i32) -> sqlx::Result<bool> {
        Ok(sqlx::query("DELETE FROM stock_company_orders WHERE id = $1")
            .bind(id)
            .execute(db)
            .await?
            .rows_affected()
            > 0)
    }
}

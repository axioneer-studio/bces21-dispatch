//! Page Stock (remplace le tableur « Gestion Stock BCES ») : trois
//! emplacements (Frigo, Placards, Poches de sang), des articles liés à des
//! entreprises, des commandes et les poches de sang.

use std::collections::HashSet;

use chrono::{Duration, NaiveDate, Utc};
use sqlx::PgConnection;

use crate::errors::{AppError, AppResult};
use crate::models::fleet::{FleetEntry, FleetRepair};
use crate::models::stock::{
    BloodBagBatch, BloodBagDestruction, BloodBagSettings, DEFAULT_LOCATIONS,
    StockCompany, StockItem, StockLocation, StockOrder, StockPriceGroup,
};
use crate::services::access::CurrentUser;
use crate::services::access::hospital::linked_employee;
use crate::services::access::training_rights::{STOCK, user_has_training_permission};
use crate::state::AppState;
use crate::utils::json::py_dumps_unicode;
use crate::utils::number::py_round;
use crate::views::dispatch::{FleetEntryOut, FleetRepairOut};
use crate::views::stock::{
    BloodBagBatchOut, BloodDestructionOut, BloodSettingsOut, StockCompanyOut,
    StockItemOut, StockLocationOut, StockOrderLine, StockOrderOut, StockPageOut,
    StockPriceGroupOut, StockStaleOut,
};

pub const ORDER_HISTORY_LIMIT: i64 = 200;
/// Liste des poches de sang : 30 jours à partir de la date de recalage.
pub const BLOOD_WINDOW_DAYS: i32 = 30;
pub const BLOOD_ITEM_NAME: &str = "Perfusion sanguine";
/// Ancien nom de l'article, renommé au prochain chargement.
const BLOOD_ITEM_OLD_NAMES: [&str; 1] = ["poche de sang"];
pub const BLOOD_DESTRUCTION_LINE: &str = "Destruction poches de sang périmées";
pub const BLOOD_ITEM_IMAGE: &str =
    "https://s3.21jumpclick.fr/21depot/fivem/items/perfusion.png";
pub const BLOOD_ITEM_EMOJI: &str = "🩸";
const STALE_AFTER_HOURS: i64 = 24;

/// Article demandé (champs déjà nettoyés).
pub struct ItemData {
    pub location: String,
    pub name: String,
    pub emoji: String,
    pub image_url: String,
    pub unit_price: f64,
    pub unit_weight: f64,
    pub base_stock: i32,
    pub current_stock: i32,
    pub out_of_stock: bool,
    pub price_group_id: Option<i32>,
    pub bulk_price: f64,
    pub day_price: f64,
    pub day_price_days: Vec<i32>,
    pub company_ids: Vec<i32>,
}

/// Ligne de commande demandée.
pub type OrderLine = StockOrderLine;

fn today(state: &AppState) -> NaiveDate {
    Utc::now().with_timezone(&state.config.timezone).date_naive()
}

fn plural(count: i64) -> &'static str {
    if count > 1 {
        "s"
    } else {
        ""
    }
}

/// Nom affiché : tuile liée, sinon nom RP, sinon pseudo Discord.
pub(crate) async fn user_name(state: &AppState, user: &CurrentUser) -> AppResult<String> {
    if let Some(employee) = linked_employee(&state.db, user).await? {
        let name =
            format!("{} {}", employee.first_name, employee.last_name).trim().to_owned();
        if !name.is_empty() {
            return Ok(name);
        }
    }
    let u = &user.user;
    let rp = format!(
        "{} {}",
        u.prenom_rp.as_deref().unwrap_or(""),
        u.nom_rp.as_deref().unwrap_or("")
    )
    .trim()
    .to_owned();
    Ok(if rp.is_empty() {
        u.discord_username.clone()
    } else {
        rp
    })
}

pub async fn can_manage(state: &AppState, user: &CurrentUser) -> AppResult<bool> {
    Ok(user_has_training_permission(&state.db, user, STOCK).await?)
}

/// « Perfusion sanguine » existe toujours, dans les Placards : son stock est
/// le total des lots (périmées comprises) et son prix le prix par poche.
pub async fn ensure_blood_item(db: &mut PgConnection) -> sqlx::Result<()> {
    let settings = BloodBagSettings::get(&mut *db).await?;
    let total = i32::try_from(BloodBagBatch::total(&mut *db).await?).unwrap_or(i32::MAX);
    let mut names = vec![BLOOD_ITEM_NAME.to_lowercase()];
    names.extend(BLOOD_ITEM_OLD_NAMES.iter().map(|n| (*n).to_owned()));
    let existing = match StockItem::blood(&mut *db).await? {
        Some(item) => Some(item),
        None => StockItem::named(&mut *db, &names).await?,
    };
    let mut item = match existing {
        Some(item) => item,
        None => {
            let bces = StockCompany::by_name(&mut *db, "bces").await?;
            let fresh = StockItem {
                id: 0,
                location: "placard".into(),
                position: -1,
                name: BLOOD_ITEM_NAME.into(),
                emoji: BLOOD_ITEM_EMOJI.into(),
                image_url: BLOOD_ITEM_IMAGE.into(),
                unit_price: settings.price_per_bag,
                unit_weight: 0.5,
                base_stock: 0,
                current_stock: total,
                out_of_stock: false,
                is_blood: true,
                price_group_id: None,
                bulk_price: 0.0,
                day_price: 0.0,
                day_price_days: String::new(),
                updated_at: Utc::now(),
                company_ids: Vec::new(),
            };
            let id = StockItem::insert(&mut *db, &fresh).await?;
            if let Some(bces) = bces {
                StockItem::set_companies(db, id, &[bces.id]).await?;
            }
            return Ok(());
        }
    };
    item.is_blood = true;
    if BLOOD_ITEM_OLD_NAMES.contains(&item.name.trim().to_lowercase().as_str()) {
        item.name = BLOOD_ITEM_NAME.into();
    }
    if item.emoji.is_empty() {
        item.emoji = BLOOD_ITEM_EMOJI.into();
    }
    item.location = "placard".into();
    item.position = -1;
    item.current_stock = total;
    item.unit_price = settings.price_per_bag;
    item.save(&mut *db).await
}

/// Note l'inventaire de l'emplacement (heure et auteur).
async fn touch_location(
    state: &AppState,
    db: &mut PgConnection,
    user: &CurrentUser,
    key: &str,
) -> AppResult<()> {
    StockLocation::ensure_defaults(&mut *db).await?;
    StockLocation::touch(&mut *db, key, &user_name(state, user).await?).await?;
    if key == "sang" {
        ensure_blood_item(db).await?;
    }
    Ok(())
}

fn settings_out(state: &AppState, s: &BloodBagSettings) -> BloodSettingsOut {
    BloodSettingsOut {
        window_start: s.window_start.unwrap_or_else(|| today(state)),
        window_days: BLOOD_WINDOW_DAYS,
        destroyer_company_id: s.destroyer_company_id,
        price_per_bag: s.price_per_bag,
        donation_threshold: s.donation_threshold,
    }
}

pub async fn page(state: &AppState, user: &CurrentUser) -> AppResult<StockPageOut> {
    let mut tx = state.db.begin().await?;
    let locations = StockLocation::ensure_defaults(&mut tx).await?;
    ensure_blood_item(&mut tx).await?;
    let settings = BloodBagSettings::get(&mut tx).await?;
    tx.commit().await?;
    let db = &state.db;
    Ok(StockPageOut {
        items: StockItem::all(db).await?.iter().map(StockItemOut::from).collect(),
        price_groups: StockPriceGroup::all(db)
            .await?
            .iter()
            .map(StockPriceGroupOut::from)
            .collect(),
        companies: StockCompany::all(db)
            .await?
            .iter()
            .map(StockCompanyOut::from)
            .collect(),
        locations: locations.iter().map(StockLocationOut::from).collect(),
        blood_batches: BloodBagBatch::all(db)
            .await?
            .iter()
            .map(BloodBagBatchOut::from)
            .collect(),
        blood_settings: settings_out(state, &settings),
        blood_destructions: BloodBagDestruction::latest(db, ORDER_HISTORY_LIMIT)
            .await?
            .iter()
            .map(BloodDestructionOut::from)
            .collect(),
        orders: StockOrder::latest(db, ORDER_HISTORY_LIMIT)
            .await?
            .iter()
            .map(StockOrderOut::from)
            .collect(),
        fleet_repairs: FleetRepair::latest(db, ORDER_HISTORY_LIMIT)
            .await?
            .iter()
            .map(FleetRepairOut::from)
            .collect(),
        fleet_entries: FleetEntry::all(db)
            .await?
            .iter()
            .map(FleetEntryOut::from)
            .collect(),
        can_manage: can_manage(state, user).await?,
    })
}

/// Emplacements sans mise à jour depuis plus de 24 h (pastille du menu).
pub async fn stale_locations(state: &AppState) -> AppResult<StockStaleOut> {
    let mut conn = state.db.acquire().await?;
    let locations = StockLocation::ensure_defaults(&mut conn).await?;
    let limit = Utc::now() - Duration::hours(STALE_AFTER_HOURS);
    let keys: Vec<String> = locations
        .into_iter()
        .filter(|l| l.updated_at.is_none_or(|at| at < limit))
        .map(|l| l.key)
        .collect();
    Ok(StockStaleOut {
        count: keys.len(),
        keys,
    })
}

// --- Groupes de prix de gros ---

fn group_not_found() -> AppError {
    AppError::not_found("Groupe de prix de gros introuvable.")
}

async fn check_group_name(
    state: &AppState,
    name: &str,
    except: Option<i32>,
) -> AppResult<()> {
    if StockPriceGroup::name_taken(&state.db, name, except).await? {
        return Err(AppError::conflict("Un groupe de prix de gros porte déjà ce nom."));
    }
    Ok(())
}

pub async fn create_price_group(
    state: &AppState,
    name: &str,
    threshold: i32,
) -> AppResult<StockPriceGroupOut> {
    let name = name.trim();
    check_group_name(state, name, None).await?;
    Ok(StockPriceGroupOut::from(
        &StockPriceGroup::insert(&state.db, name, threshold).await?,
    ))
}

pub async fn update_price_group(
    state: &AppState,
    id: i32,
    name: &str,
    threshold: i32,
) -> AppResult<StockPriceGroupOut> {
    StockPriceGroup::find(&state.db, id).await?.ok_or_else(group_not_found)?;
    let name = name.trim();
    check_group_name(state, name, Some(id)).await?;
    Ok(StockPriceGroupOut::from(
        &StockPriceGroup::update(&state.db, id, name, threshold).await?,
    ))
}

pub async fn delete_price_group(state: &AppState, id: i32) -> AppResult<()> {
    StockPriceGroup::find(&state.db, id).await?.ok_or_else(group_not_found)?;
    StockPriceGroup::delete(&state.db, id).await?;
    Ok(())
}

// --- Entreprises ---

fn company_not_found() -> AppError {
    AppError::not_found("Entreprise introuvable.")
}

async fn check_company_name(
    state: &AppState,
    name: &str,
    except: Option<i32>,
) -> AppResult<()> {
    if StockCompany::name_taken(&state.db, name, except).await? {
        return Err(AppError::conflict("Une entreprise porte déjà ce nom."));
    }
    Ok(())
}

pub async fn create_company(
    state: &AppState,
    name: &str,
    logo_url: &str,
    orderable: bool,
    fleet_repair: bool,
) -> AppResult<StockCompanyOut> {
    let name = name.trim();
    check_company_name(state, name, None).await?;
    Ok(StockCompanyOut::from(
        &StockCompany::insert(&state.db, name, logo_url.trim(), orderable, fleet_repair)
            .await?,
    ))
}

pub async fn update_company(
    state: &AppState,
    id: i32,
    name: &str,
    logo_url: &str,
    orderable: bool,
    fleet_repair: bool,
) -> AppResult<StockCompanyOut> {
    StockCompany::find(&state.db, id).await?.ok_or_else(company_not_found)?;
    let name = name.trim();
    check_company_name(state, name, Some(id)).await?;
    Ok(StockCompanyOut::from(
        &StockCompany::update(
            &state.db,
            id,
            name,
            logo_url.trim(),
            orderable,
            fleet_repair,
        )
        .await?,
    ))
}

pub async fn delete_company(state: &AppState, id: i32) -> AppResult<()> {
    StockCompany::find(&state.db, id).await?.ok_or_else(company_not_found)?;
    StockCompany::delete(&state.db, id).await?;
    Ok(())
}

// --- Articles ---

async fn checked_companies(db: &mut PgConnection, ids: &[i32]) -> AppResult<Vec<i32>> {
    let unique: Vec<i32> =
        ids.iter().copied().collect::<HashSet<_>>().into_iter().collect();
    if !unique.is_empty()
        && StockCompany::count_ids(&mut *db, &unique).await? != unique.len() as i64
    {
        return Err(company_not_found());
    }
    Ok(unique)
}

async fn check_price_group(db: &mut PgConnection, id: Option<i32>) -> AppResult<()> {
    if let Some(id) = id
        && StockPriceGroup::find(&mut *db, id).await?.is_none()
    {
        return Err(group_not_found());
    }
    Ok(())
}

/// Article modifiable : « Perfusion sanguine » est en lecture seule (sauf
/// `allow_blood`).
async fn get_item(
    db: &mut PgConnection,
    id: i32,
    allow_blood: bool,
) -> AppResult<StockItem> {
    let item = StockItem::find(&mut *db, id)
        .await?
        .ok_or_else(|| AppError::not_found("Article introuvable."))?;
    if item.is_blood && !allow_blood {
        return Err(AppError::bad_request(
            "« Perfusion sanguine » est en lecture seule : son stock se met à jour depuis la liste des poches de sang.",
        ));
    }
    Ok(item)
}

fn apply_item(item: &mut StockItem, data: &ItemData) {
    item.name = data.name.trim().to_owned();
    item.emoji = data.emoji.trim().to_owned();
    item.image_url = data.image_url.trim().to_owned();
    item.unit_price = data.unit_price;
    item.unit_weight = data.unit_weight;
    item.base_stock = data.base_stock;
    item.current_stock = data.current_stock;
    item.out_of_stock = data.out_of_stock;
    item.price_group_id = data.price_group_id;
    item.bulk_price = data.bulk_price;
    item.day_price = data.day_price;
    let mut days = data.day_price_days.clone();
    days.sort_unstable();
    days.dedup();
    item.day_price_days = days.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
}

/// Renumérote 0, 1, 2… dans l'ordre donné.
async fn renumber(db: &mut PgConnection, ids: &[i32]) -> sqlx::Result<()> {
    for (position, id) in ids.iter().enumerate() {
        StockItem::set_position(&mut *db, *id, position as i32).await?;
    }
    Ok(())
}

/// Range l'article à sa place alphabétique (ordre des points de code), sans
/// changer l'ordre des autres.
async fn insert_alphabetically(
    db: &mut PgConnection,
    id: i32,
    name: &str,
    location: &str,
) -> sqlx::Result<()> {
    let others: Vec<StockItem> = StockItem::of_location(&mut *db, location)
        .await?
        .into_iter()
        .filter(|o| o.id != id)
        .collect();
    let index =
        others.iter().position(|o| o.name.as_str() > name).unwrap_or(others.len());
    let mut ids: Vec<i32> = others.iter().map(|o| o.id).collect();
    ids.insert(index, id);
    renumber(db, &ids).await
}

async fn item_out(db: &mut PgConnection, id: i32) -> AppResult<StockItemOut> {
    let item = StockItem::find(db, id)
        .await?
        .ok_or_else(|| AppError::not_found("Article introuvable."))?;
    Ok(StockItemOut::from(&item))
}

pub async fn create_item(
    state: &AppState,
    data: ItemData,
    user: &CurrentUser,
) -> AppResult<StockItemOut> {
    let mut tx = state.db.begin().await?;
    check_price_group(&mut tx, data.price_group_id).await?;
    let mut item = StockItem {
        id: 0,
        location: data.location.clone(),
        position: 0,
        name: String::new(),
        emoji: String::new(),
        image_url: String::new(),
        unit_price: 0.0,
        unit_weight: 0.0,
        base_stock: 0,
        current_stock: 0,
        out_of_stock: false,
        is_blood: false,
        price_group_id: None,
        bulk_price: 0.0,
        day_price: 0.0,
        day_price_days: String::new(),
        updated_at: Utc::now(),
        company_ids: Vec::new(),
    };
    apply_item(&mut item, &data);
    let companies = checked_companies(&mut tx, &data.company_ids).await?;
    let id = StockItem::insert(&mut *tx, &item).await?;
    StockItem::set_companies(&mut tx, id, &companies).await?;
    insert_alphabetically(&mut tx, id, &item.name, &data.location).await?;
    if item.current_stock != 0 {
        // Un article arrive avec du stock : l'inventaire de l'emplacement change.
        touch_location(state, &mut tx, user, &data.location).await?;
    }
    let out = item_out(&mut tx, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn update_item(
    state: &AppState,
    id: i32,
    data: ItemData,
    user: &CurrentUser,
) -> AppResult<StockItemOut> {
    let mut tx = state.db.begin().await?;
    let mut item = get_item(&mut tx, id, true).await?;
    if item.is_blood {
        // Se modifient : emoji, image, poids, stock de base et entreprises.
        let emoji = data.emoji.trim();
        let image = data.image_url.trim();
        item.emoji = if emoji.is_empty() {
            BLOOD_ITEM_EMOJI.into()
        } else {
            emoji.to_owned()
        };
        item.image_url = if image.is_empty() {
            BLOOD_ITEM_IMAGE.into()
        } else {
            image.to_owned()
        };
        item.unit_weight = data.unit_weight;
        item.base_stock = data.base_stock;
        let companies = checked_companies(&mut tx, &data.company_ids).await?;
        item.save(&mut *tx).await?;
        StockItem::set_companies(&mut tx, item.id, &companies).await?;
        let out = item_out(&mut tx, id).await?;
        tx.commit().await?;
        return Ok(out);
    }
    let previous_location = item.location.clone();
    let previous_stock = item.current_stock;
    check_price_group(&mut tx, data.price_group_id).await?;
    apply_item(&mut item, &data);
    let companies = checked_companies(&mut tx, &data.company_ids).await?;
    item.location = data.location.clone();
    item.save(&mut *tx).await?;
    StockItem::set_companies(&mut tx, item.id, &companies).await?;
    if data.location != previous_location {
        // Déplacé : sa place alphabétique dans le nouvel emplacement.
        insert_alphabetically(&mut tx, item.id, &item.name, &data.location).await?;
        let rest: Vec<i32> = StockItem::of_location(&mut *tx, &previous_location)
            .await?
            .into_iter()
            .filter(|o| o.id != item.id)
            .map(|o| o.id)
            .collect();
        renumber(&mut tx, &rest).await?;
    }
    // La date de mise à jour ne suit que le stock actuel.
    if item.current_stock != previous_stock {
        touch_location(state, &mut tx, user, &data.location).await?;
    }
    let out = item_out(&mut tx, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn set_current_stock(
    state: &AppState,
    id: i32,
    current: i32,
    user: &CurrentUser,
) -> AppResult<StockItemOut> {
    let mut tx = state.db.begin().await?;
    let mut item = get_item(&mut tx, id, false).await?;
    item.current_stock = current;
    item.save(&mut *tx).await?;
    touch_location(state, &mut tx, user, &item.location).await?;
    let out = item_out(&mut tx, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn delete_item(state: &AppState, id: i32) -> AppResult<()> {
    let mut tx = state.db.begin().await?;
    let item = get_item(&mut tx, id, false).await?;
    StockItem::delete(&mut *tx, item.id).await?;
    let rest: Vec<i32> = StockItem::of_location(&mut *tx, &item.location)
        .await?
        .iter()
        .map(|o| o.id)
        .collect();
    renumber(&mut tx, &rest).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn reorder_items(
    state: &AppState,
    location: &str,
    item_ids: &[i32],
) -> AppResult<()> {
    let mut tx = state.db.begin().await?;
    let current: HashSet<i32> =
        StockItem::of_location(&mut *tx, location).await?.iter().map(|i| i.id).collect();
    let wanted: HashSet<i32> = item_ids.iter().copied().collect();
    if wanted != current || item_ids.len() != current.len() {
        return Err(AppError::conflict(
            "La liste a changé entre-temps : rechargez la page.",
        ));
    }
    renumber(&mut tx, item_ids).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn sort_items(state: &AppState, location: &str) -> AppResult<()> {
    let mut tx = state.db.begin().await?;
    let mut items = StockItem::of_location(&mut *tx, location).await?;
    items.sort_by(|a, b| a.name.cmp(&b.name));
    let ids: Vec<i32> = items.iter().map(|i| i.id).collect();
    renumber(&mut tx, &ids).await?;
    tx.commit().await?;
    Ok(())
}

// --- Emplacements ---

fn location_not_found() -> AppError {
    AppError::not_found("Emplacement introuvable.")
}

pub async fn update_location(
    state: &AppState,
    key: &str,
    capacity: f64,
) -> AppResult<StockLocationOut> {
    let mut tx = state.db.begin().await?;
    StockLocation::ensure_defaults(&mut tx).await?;
    let location = StockLocation::set_capacity(&mut *tx, key, capacity)
        .await?
        .ok_or_else(location_not_found)?;
    tx.commit().await?;
    Ok(StockLocationOut::from(&location))
}

/// « Mise à jour » du tableur : note l'heure du dernier inventaire.
pub async fn mark_location_updated(
    state: &AppState,
    key: &str,
    user: &CurrentUser,
) -> AppResult<StockLocationOut> {
    if !DEFAULT_LOCATIONS.iter().any(|(k, _)| *k == key) {
        return Err(location_not_found());
    }
    let mut tx = state.db.begin().await?;
    touch_location(state, &mut tx, user, key).await?;
    let location =
        StockLocation::find(&mut *tx, key).await?.ok_or_else(location_not_found)?;
    tx.commit().await?;
    Ok(StockLocationOut::from(&location))
}

// --- Poches de sang ---

/// Un lot par date de péremption : la quantité remplace celle du lot ; 0 le retire.
pub async fn upsert_blood_batch(
    state: &AppState,
    expires_on: NaiveDate,
    quantity: i32,
    user: &CurrentUser,
) -> AppResult<BloodBagBatchOut> {
    let mut tx = state.db.begin().await?;
    let batch = BloodBagBatch::on_date(&mut *tx, expires_on, None).await?;
    let out = if quantity == 0 {
        if let Some(batch) = batch {
            BloodBagBatch::delete(&mut *tx, batch.id).await?;
        }
        BloodBagBatchOut {
            id: 0,
            expires_on,
            quantity: 0,
        }
    } else {
        let saved = match batch {
            Some(batch) => {
                BloodBagBatch::update(&mut *tx, batch.id, expires_on, quantity).await?
            }
            None => BloodBagBatch::insert(&mut *tx, expires_on, quantity).await?,
        };
        BloodBagBatchOut::from(&saved)
    };
    touch_location(state, &mut tx, user, "sang").await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn update_blood_batch(
    state: &AppState,
    id: i32,
    expires_on: NaiveDate,
    quantity: i32,
    user: &CurrentUser,
) -> AppResult<BloodBagBatchOut> {
    let mut tx = state.db.begin().await?;
    BloodBagBatch::find(&mut *tx, id)
        .await?
        .ok_or_else(|| AppError::not_found("Lot introuvable."))?;
    if BloodBagBatch::on_date(&mut *tx, expires_on, Some(id)).await?.is_some() {
        return Err(AppError::conflict("Un lot existe déjà à cette date de péremption."));
    }
    let batch = BloodBagBatch::update(&mut *tx, id, expires_on, quantity).await?;
    touch_location(state, &mut tx, user, "sang").await?;
    tx.commit().await?;
    Ok(BloodBagBatchOut::from(&batch))
}

pub async fn delete_blood_batch(state: &AppState, id: i32) -> AppResult<()> {
    BloodBagBatch::find(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("Lot introuvable."))?;
    BloodBagBatch::delete(&state.db, id).await?;
    Ok(())
}

/// Recalage : la date choisie devient le premier jour de la liste. Hors pôle
/// Stock, impossible de recaler après des poches encore en stock.
pub async fn set_blood_window(
    state: &AppState,
    start: NaiveDate,
    user: &CurrentUser,
) -> AppResult<BloodSettingsOut> {
    if !can_manage(state, user).await? {
        let before = BloodBagBatch::total_before(&state.db, start).await?;
        if before > 0 {
            return Err(AppError::forbidden(format!(
                "Il reste {before} poche{} avant le {} : seul le pôle Stock peut recaler après des poches.",
                plural(before),
                start.format("%d/%m/%Y")
            )));
        }
    }
    let mut tx = state.db.begin().await?;
    let mut settings = BloodBagSettings::get(&mut tx).await?;
    settings.window_start = Some(start);
    settings.save(&mut *tx).await?;
    tx.commit().await?;
    Ok(settings_out(state, &settings))
}

pub async fn set_blood_destroyer(
    state: &AppState,
    company_id: Option<i32>,
    price_per_bag: f64,
) -> AppResult<BloodSettingsOut> {
    let mut tx = state.db.begin().await?;
    if let Some(id) = company_id
        && StockCompany::find(&mut *tx, id).await?.is_none()
    {
        return Err(company_not_found());
    }
    let mut settings = BloodBagSettings::get(&mut tx).await?;
    settings.destroyer_company_id = company_id;
    settings.price_per_bag = price_per_bag;
    settings.save(&mut *tx).await?;
    // Le prix de « Perfusion sanguine » suit le prix par poche.
    ensure_blood_item(&mut tx).await?;
    tx.commit().await?;
    Ok(settings_out(state, &settings))
}

pub async fn set_blood_donation(
    state: &AppState,
    threshold: i32,
) -> AppResult<BloodSettingsOut> {
    let mut tx = state.db.begin().await?;
    let mut settings = BloodBagSettings::get(&mut tx).await?;
    settings.donation_threshold = threshold;
    settings.save(&mut *tx).await?;
    tx.commit().await?;
    Ok(settings_out(state, &settings))
}

/// Vérifie qu'une destruction est possible : entreprise choisie (et la même
/// que `company_id`), assez de poches périmées. Rend les lots périmés.
async fn check_destruction(
    state: &AppState,
    db: &mut PgConnection,
    quantity: i64,
    company_id: Option<i32>,
) -> AppResult<(BloodBagSettings, StockCompany, Vec<BloodBagBatch>)> {
    let settings = BloodBagSettings::get(&mut *db).await?;
    let company = match settings.destroyer_company_id {
        Some(id) => StockCompany::find(&mut *db, id).await?,
        None => None,
    };
    let Some(company) = company else {
        return Err(AppError::bad_request(
            "Choisissez d’abord l’entreprise qui détruit les poches périmées.",
        ));
    };
    if company_id.is_some_and(|id| id != company.id) {
        return Err(AppError::bad_request(format!(
            "C’est {} qui détruit les poches périmées.",
            company.name
        )));
    }
    let expired = BloodBagBatch::expired(&mut *db, today(state)).await?;
    let available: i64 = expired.iter().map(|b| i64::from(b.quantity)).sum();
    if quantity > available {
        return Err(AppError::bad_request(format!(
            "Il n’y a que {available} poche{s} périmée{s}.",
            s = plural(available)
        )));
    }
    Ok((settings, company, expired))
}

/// Sort du stock les poches périmées les plus anciennes et note la
/// destruction « En attente » (sans valider la transaction).
async fn destroy_expired(
    state: &AppState,
    db: &mut PgConnection,
    user: &CurrentUser,
    quantity: i64,
    company_id: Option<i32>,
) -> AppResult<BloodBagDestruction> {
    let (settings, company, expired) =
        check_destruction(state, db, quantity, company_id).await?;
    let mut remaining = quantity;
    for batch in expired {
        if remaining <= 0 {
            break;
        }
        let taken = i64::from(batch.quantity).min(remaining);
        remaining -= taken;
        if taken == i64::from(batch.quantity) {
            BloodBagBatch::delete(&mut *db, batch.id).await?;
        } else {
            BloodBagBatch::update(
                &mut *db,
                batch.id,
                batch.expires_on,
                batch.quantity - taken as i32,
            )
            .await?;
        }
    }
    let by = user_name(state, user).await?;
    let entry = BloodBagDestruction::insert(
        &mut *db,
        &company,
        quantity as i32,
        settings.price_per_bag,
        &by,
    )
    .await?;
    touch_location(state, db, user, "sang").await?;
    Ok(entry)
}

pub async fn create_blood_destruction(
    state: &AppState,
    quantity: i64,
    user: &CurrentUser,
) -> AppResult<BloodDestructionOut> {
    let mut tx = state.db.begin().await?;
    let entry = destroy_expired(state, &mut tx, user, quantity, None).await?;
    tx.commit().await?;
    Ok(BloodDestructionOut::from(&entry))
}

pub async fn set_blood_destruction_status(
    state: &AppState,
    id: i32,
    status: &str,
) -> AppResult<BloodDestructionOut> {
    let entry = BloodBagDestruction::set_status(&state.db, id, status)
        .await?
        .ok_or_else(|| AppError::not_found("Destruction introuvable."))?;
    Ok(BloodDestructionOut::from(&entry))
}

/// Retire la destruction de l'historique (les poches ne reviennent pas).
pub async fn delete_blood_destruction(state: &AppState, id: i32) -> AppResult<()> {
    if !BloodBagDestruction::delete(&state.db, id).await? {
        return Err(AppError::not_found("Destruction introuvable."));
    }
    Ok(())
}

// --- Commandes ---

pub async fn create_order(
    state: &AppState,
    company_id: i32,
    lines: Vec<OrderLine>,
    destroy_blood: i64,
    user: &CurrentUser,
) -> AppResult<StockOrderOut> {
    let mut tx = state.db.begin().await?;
    let company =
        StockCompany::find(&mut *tx, company_id).await?.ok_or_else(company_not_found)?;
    let mut lines: Vec<OrderLine> =
        lines.into_iter().filter(|l| l.quantity > 0).collect();
    if lines.is_empty() && destroy_blood == 0 {
        return Err(AppError::bad_request("Sélectionnez au moins un article."));
    }
    if destroy_blood > 0 {
        // Le stock ne bouge pas encore : les poches ne sortent qu'à la mise à
        // jour du stock, une fois la commande livrée.
        let (settings, ..) =
            check_destruction(state, &mut tx, destroy_blood, Some(company.id)).await?;
        lines.push(StockOrderLine {
            item_id: None,
            name: BLOOD_DESTRUCTION_LINE.into(),
            image_url: BLOOD_ITEM_IMAGE.into(),
            quantity: destroy_blood,
            unit_price: settings.price_per_bag,
            unit_weight: 0.0,
        });
    }
    let total_price =
        py_round(lines.iter().map(|l| l.quantity as f64 * l.unit_price).sum(), 2);
    let total_weight =
        py_round(lines.iter().map(|l| l.quantity as f64 * l.unit_weight).sum(), 3);
    let by = user_name(state, user).await?;
    let order = StockOrder::insert(
        &mut *tx,
        &company,
        &by,
        &py_dumps_unicode(&lines),
        total_price,
        total_weight,
    )
    .await?;
    tx.commit().await?;
    Ok(StockOrderOut::from(&order))
}

pub async fn set_order_status(
    state: &AppState,
    id: i32,
    status: &str,
) -> AppResult<StockOrderOut> {
    let order = StockOrder::set_status(&state.db, id, status)
        .await?
        .ok_or_else(|| AppError::not_found("Commande introuvable."))?;
    Ok(StockOrderOut::from(&order))
}

/// Met le stock à jour avec une commande livrée, une seule fois : les
/// articles reçus sont ajoutés, les poches de sang reçues forment un lot qui
/// périme le `blood_expires_on`, les poches périmées confiées sont détruites.
pub async fn apply_order(
    state: &AppState,
    id: i32,
    blood_expires_on: Option<NaiveDate>,
    user: &CurrentUser,
) -> AppResult<StockOrderOut> {
    let mut tx = state.db.begin().await?;
    let order = StockOrder::find(&mut *tx, id)
        .await?
        .ok_or_else(|| AppError::not_found("Commande introuvable."))?;
    if order.applied_at.is_some() {
        return Err(AppError::bad_request(
            "Le stock a déjà été mis à jour avec cette commande.",
        ));
    }
    if order.status != "delivered" {
        return Err(AppError::bad_request("Marquez d’abord la commande comme livrée."));
    }
    let lines = StockOrderOut::from(&order).lines;
    let mut touched: Vec<String> = Vec::new();
    for line in &lines {
        if line.quantity <= 0 {
            continue;
        }
        if line.item_id.is_none() && line.name == BLOOD_DESTRUCTION_LINE {
            destroy_expired(state, &mut tx, user, line.quantity, order.company_id)
                .await?;
            continue;
        }
        let Some(item_id) = line.item_id else {
            continue;
        };
        // Article retiré du catalogue depuis la commande : rien à ajouter.
        let Some(mut item) = StockItem::find(&mut *tx, item_id).await? else {
            continue;
        };
        let quantity = i32::try_from(line.quantity).unwrap_or(i32::MAX);
        if item.is_blood {
            let Some(expires_on) = blood_expires_on else {
                return Err(AppError::bad_request(
                    "Indiquez la date de péremption des poches de sang reçues.",
                ));
            };
            match BloodBagBatch::on_date(&mut *tx, expires_on, None).await? {
                Some(batch) => {
                    BloodBagBatch::update(
                        &mut *tx,
                        batch.id,
                        expires_on,
                        batch.quantity.saturating_add(quantity),
                    )
                    .await?;
                }
                None => {
                    BloodBagBatch::insert(&mut *tx, expires_on, quantity).await?;
                }
            }
            touched.push("sang".into());
        } else {
            item.current_stock = item.current_stock.saturating_add(quantity);
            item.save(&mut *tx).await?;
            touched.push(item.location.clone());
        }
    }
    touched.sort();
    touched.dedup();
    for key in &touched {
        touch_location(state, &mut tx, user, key).await?;
    }
    let by = user_name(state, user).await?;
    let order = StockOrder::mark_applied(&mut *tx, id, &by).await?;
    tx.commit().await?;
    Ok(StockOrderOut::from(&order))
}

pub async fn delete_order(state: &AppState, id: i32) -> AppResult<()> {
    if !StockOrder::delete(&state.db, id).await? {
        return Err(AppError::not_found("Commande introuvable."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_lines_are_stored_like_python() {
        let line = StockOrderLine {
            item_id: Some(3),
            name: "Gaze é".into(),
            image_url: String::new(),
            quantity: 2,
            unit_price: 5.0,
            unit_weight: 0.25,
        };
        assert_eq!(
            py_dumps_unicode(&vec![line]),
            r#"[{"item_id": 3, "name": "Gaze é", "image_url": "", "quantity": 2, "unit_price": 5.0, "unit_weight": 0.25}]"#
        );
    }
}

//! Corps de requête de la page Stock.

use chrono::NaiveDate;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::services::stock::ItemData;
use crate::utils::checks::{Checks, Input};
use crate::views::stock::StockOrderLine;

pub const LOCATIONS: [&str; 3] = ["frigo", "placard", "sang"];
pub const ORDER_STATUSES: [&str; 3] = ["pending", "delivered", "unknown"];

fn yes() -> bool {
    true
}

fn hundred() -> i32 {
    100
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StockCompanyRequest {
    pub name: String,
    #[serde(default)]
    pub logo_url: String,
    #[serde(default = "yes")]
    pub orderable: bool,
    /// Peut faire la répa flotte (sans prix).
    #[serde(default)]
    pub fleet_repair: bool,
}

impl Input for StockCompanyRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.length(&["name"], &self.name, 1, 80);
        checks.max_len(&["logo_url"], &self.logo_url, 500);
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StockPriceGroupRequest {
    pub name: String,
    #[serde(default = "hundred")]
    pub threshold: i32,
}

impl Input for StockPriceGroupRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.length(&["name"], &self.name, 1, 80);
        checks.ge(&["threshold"], self.threshold, 0);
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StockItemRequest {
    /// `frigo`, `placard` ou `sang`.
    #[serde(deserialize_with = "crate::utils::fields::literal")]
    pub location: String,
    pub name: String,
    #[serde(default)]
    pub emoji: String,
    #[serde(default)]
    pub image_url: String,
    #[serde(default)]
    pub unit_price: f64,
    #[serde(default)]
    pub unit_weight: f64,
    #[serde(default)]
    pub base_stock: i32,
    #[serde(default)]
    pub current_stock: i32,
    #[serde(default)]
    pub out_of_stock: bool,
    #[serde(default)]
    pub price_group_id: Option<i32>,
    #[serde(default)]
    pub bulk_price: f64,
    #[serde(default)]
    pub day_price: f64,
    /// Jours ISO (1 = lundi … 7 = dimanche).
    #[serde(default)]
    pub day_price_days: Vec<i32>,
    #[serde(default)]
    pub company_ids: Vec<i32>,
}

impl Input for StockItemRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.one_of(&["location"], &self.location, &LOCATIONS);
        checks.length(&["name"], &self.name, 1, 120);
        checks.max_len(&["emoji"], &self.emoji, 16);
        checks.max_len(&["image_url"], &self.image_url, 500);
        checks.ge(&["unit_price"], self.unit_price, 0.0);
        checks.ge(&["unit_weight"], self.unit_weight, 0.0);
        checks.ge(&["base_stock"], self.base_stock, 0);
        checks.ge(&["current_stock"], self.current_stock, 0);
        checks.ge(&["bulk_price"], self.bulk_price, 0.0);
        checks.ge(&["day_price"], self.day_price, 0.0);
        for (index, day) in self.day_price_days.iter().enumerate() {
            let index = index.to_string();
            checks.range(&["day_price_days", &index], *day, 1, 7);
        }
    }
}

impl From<StockItemRequest> for ItemData {
    fn from(p: StockItemRequest) -> Self {
        Self {
            location: p.location,
            name: p.name,
            emoji: p.emoji,
            image_url: p.image_url,
            unit_price: p.unit_price,
            unit_weight: p.unit_weight,
            base_stock: p.base_stock,
            current_stock: p.current_stock,
            out_of_stock: p.out_of_stock,
            price_group_id: p.price_group_id,
            bulk_price: p.bulk_price,
            day_price: p.day_price,
            day_price_days: p.day_price_days,
            company_ids: p.company_ids,
        }
    }
}

/// Mise à jour rapide du stock actuel d'un article.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StockCurrentRequest {
    pub current_stock: i32,
}

impl Input for StockCurrentRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.ge(&["current_stock"], self.current_stock, 0);
    }
}

/// Nouvel ordre des articles d'un emplacement (tous ses identifiants).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StockReorderRequest {
    #[serde(deserialize_with = "crate::utils::fields::literal")]
    pub location: String,
    pub item_ids: Vec<i32>,
}

impl Input for StockReorderRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.one_of(&["location"], &self.location, &LOCATIONS);
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StockSortRequest {
    #[serde(deserialize_with = "crate::utils::fields::literal")]
    pub location: String,
}

impl Input for StockSortRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.one_of(&["location"], &self.location, &LOCATIONS);
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StockLocationRequest {
    pub capacity_kg: f64,
}

impl Input for StockLocationRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.ge(&["capacity_kg"], self.capacity_kg, 0.0);
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BloodBagBatchRequest {
    pub expires_on: NaiveDate,
    pub quantity: i32,
}

impl Input for BloodBagBatchRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.ge(&["quantity"], self.quantity, 0);
    }
}

/// Recalage : la date choisie devient le premier jour de la liste.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BloodWindowRequest {
    pub start: NaiveDate,
}

impl Input for BloodWindowRequest {}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BloodDestroyerRequest {
    /// Obligatoire (peut valoir `null`).
    #[serde(deserialize_with = "crate::utils::patch::nullable")]
    #[schema(required = true)]
    pub company_id: Option<i32>,
    pub price_per_bag: f64,
}

impl Input for BloodDestroyerRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.ge(&["price_per_bag"], self.price_per_bag, 0.0);
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BloodDonationRequest {
    pub threshold: i32,
}

impl Input for BloodDonationRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.range(&["threshold"], self.threshold, 0, 100_000);
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BloodDestructionCreate {
    pub quantity: i64,
}

impl Input for BloodDestructionCreate {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.gt(&["quantity"], self.quantity, 0);
    }
}

/// Ligne de commande reçue (champs inconnus refusés).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StockOrderLineRequest {
    #[serde(default)]
    pub item_id: Option<i32>,
    pub name: String,
    #[serde(default)]
    pub image_url: String,
    pub quantity: i64,
    pub unit_price: f64,
    pub unit_weight: f64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StockOrderCreate {
    pub company_id: i32,
    #[serde(default)]
    pub lines: Vec<StockOrderLineRequest>,
    /// Poches périmées confiées à l'entreprise avec la commande.
    #[serde(default)]
    pub destroy_blood: i64,
}

impl Input for StockOrderCreate {
    fn prepare(&mut self, checks: &mut Checks) {
        for (index, line) in self.lines.iter().enumerate() {
            let index = index.to_string();
            checks.length(&["lines", &index, "name"], &line.name, 1, 120);
            checks.max_len(&["lines", &index, "image_url"], &line.image_url, 500);
            checks.gt(&["lines", &index, "quantity"], line.quantity, 0);
            checks.ge(&["lines", &index, "unit_price"], line.unit_price, 0.0);
            checks.ge(&["lines", &index, "unit_weight"], line.unit_weight, 0.0);
        }
        checks.ge(&["destroy_blood"], self.destroy_blood, 0);
    }
}

impl StockOrderCreate {
    pub fn order_lines(&self) -> Vec<StockOrderLine> {
        self.lines
            .iter()
            .map(|l| StockOrderLine {
                item_id: l.item_id,
                name: l.name.clone(),
                image_url: l.image_url.clone(),
                quantity: l.quantity,
                unit_price: l.unit_price,
                unit_weight: l.unit_weight,
            })
            .collect()
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StockOrderStatusRequest {
    /// `pending`, `delivered` ou `unknown`.
    #[serde(deserialize_with = "crate::utils::fields::literal")]
    pub status: String,
}

/// Mise à jour du stock avec une commande livrée.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StockOrderApplyRequest {
    /// Péremption des poches de sang reçues (obligatoire s'il y en a).
    #[serde(default)]
    pub blood_expires_on: Option<NaiveDate>,
}

impl Input for StockOrderApplyRequest {
    fn prepare(&mut self, _: &mut Checks) {}
}

impl Input for StockOrderStatusRequest {
    fn prepare(&mut self, checks: &mut Checks) {
        checks.one_of(&["status"], &self.status, &ORDER_STATUSES);
    }
}

//! Vues de la page Stock.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::models::stock::{
    BloodBagBatch, BloodBagDestruction, StockCompany, StockItem, StockLocation,
    StockOrder, StockPriceGroup,
};
use crate::utils::time;
use crate::views::dispatch::{FleetEntryOut, FleetRepairOut};

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct StockCompanyOut {
    pub id: i32,
    pub name: String,
    pub logo_url: String,
    pub orderable: bool,
    pub fleet_repair: bool,
}

impl From<&StockCompany> for StockCompanyOut {
    fn from(c: &StockCompany) -> Self {
        Self {
            id: c.id,
            name: c.name.clone(),
            logo_url: c.logo_url.clone(),
            orderable: c.orderable,
            fleet_repair: c.fleet_repair,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct StockPriceGroupOut {
    pub id: i32,
    pub name: String,
    pub threshold: i32,
}

impl From<&StockPriceGroup> for StockPriceGroupOut {
    fn from(g: &StockPriceGroup) -> Self {
        Self {
            id: g.id,
            name: g.name.clone(),
            threshold: g.threshold,
        }
    }
}

/// Jours ISO de `day_price_days` (`"1,5"` → `[1, 5]`).
pub fn parse_days(value: &str) -> Vec<i32> {
    value
        .split(',')
        .filter(|part| {
            !part.trim().is_empty() && part.trim().chars().all(|c| c.is_ascii_digit())
        })
        .filter_map(|part| part.trim().parse().ok())
        .collect()
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct StockItemOut {
    pub id: i32,
    /// `frigo`, `placard` ou `sang`.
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
    /// Article système « Perfusion sanguine » : lecture seule, stock calculé.
    pub is_blood: bool,
    pub price_group_id: Option<i32>,
    pub bulk_price: f64,
    pub day_price: f64,
    /// Jours ISO (1 = lundi … 7 = dimanche) où `day_price` s'applique.
    pub day_price_days: Vec<i32>,
    pub company_ids: Vec<i32>,
    #[serde(serialize_with = "time::utc")]
    pub updated_at: DateTime<Utc>,
}

impl From<&StockItem> for StockItemOut {
    fn from(i: &StockItem) -> Self {
        Self {
            id: i.id,
            location: i.location.clone(),
            position: i.position,
            name: i.name.clone(),
            emoji: i.emoji.clone(),
            image_url: i.image_url.clone(),
            unit_price: i.unit_price,
            unit_weight: i.unit_weight,
            base_stock: i.base_stock,
            current_stock: i.current_stock,
            out_of_stock: i.out_of_stock,
            is_blood: i.is_blood,
            price_group_id: i.price_group_id,
            bulk_price: i.bulk_price,
            day_price: i.day_price,
            day_price_days: parse_days(&i.day_price_days),
            company_ids: i.company_ids.clone(),
            updated_at: i.updated_at,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct StockLocationOut {
    pub key: String,
    pub capacity_kg: f64,
    #[serde(serialize_with = "time::opt_utc")]
    pub updated_at: Option<DateTime<Utc>>,
    pub updated_by: String,
}

impl From<&StockLocation> for StockLocationOut {
    fn from(l: &StockLocation) -> Self {
        Self {
            key: l.key.clone(),
            capacity_kg: l.capacity_kg,
            updated_at: l.updated_at,
            updated_by: l.updated_by.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct BloodBagBatchOut {
    pub id: i32,
    pub expires_on: NaiveDate,
    pub quantity: i32,
}

impl From<&BloodBagBatch> for BloodBagBatchOut {
    fn from(b: &BloodBagBatch) -> Self {
        Self {
            id: b.id,
            expires_on: b.expires_on,
            quantity: b.quantity,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct BloodSettingsOut {
    pub window_start: NaiveDate,
    pub window_days: i32,
    pub destroyer_company_id: Option<i32>,
    pub price_per_bag: f64,
    pub donation_threshold: i32,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct BloodDestructionOut {
    pub id: i32,
    pub company_id: Option<i32>,
    pub company_name: String,
    pub quantity: i32,
    pub unit_price: f64,
    pub destroyed_by: String,
    /// `pending`, `delivered` ou `unknown`.
    pub status: String,
    #[serde(serialize_with = "time::utc")]
    pub created_at: DateTime<Utc>,
}

impl From<&BloodBagDestruction> for BloodDestructionOut {
    fn from(d: &BloodBagDestruction) -> Self {
        Self {
            id: d.id,
            company_id: d.company_id,
            company_name: d.company_name.clone(),
            quantity: d.quantity,
            unit_price: d.unit_price,
            destroyed_by: d.destroyed_by.clone(),
            status: d.status.clone(),
            created_at: d.created_at,
        }
    }
}

/// Ligne d'une commande (aussi le format enregistré en base).
#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
pub struct StockOrderLine {
    #[serde(default)]
    pub item_id: Option<i32>,
    pub name: String,
    #[serde(default)]
    pub image_url: String,
    pub quantity: i64,
    pub unit_price: f64,
    pub unit_weight: f64,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct StockOrderOut {
    pub id: i32,
    pub company_id: Option<i32>,
    pub company_name: String,
    pub ordered_by: String,
    pub status: String,
    pub lines: Vec<StockOrderLine>,
    pub total_price: f64,
    pub total_weight: f64,
    #[serde(serialize_with = "time::utc")]
    pub created_at: DateTime<Utc>,
    /// Stock mis à jour avec la commande (`None` : pas encore).
    #[serde(serialize_with = "time::opt_utc")]
    pub applied_at: Option<DateTime<Utc>>,
    /// Qui l'a fait ; vide pour les commandes d'avant la mise à jour en un clic.
    pub applied_by: Option<String>,
}

impl From<&StockOrder> for StockOrderOut {
    fn from(o: &StockOrder) -> Self {
        let raw: Vec<serde_json::Value> =
            serde_json::from_str(&o.lines).unwrap_or_default();
        Self {
            id: o.id,
            company_id: o.company_id,
            company_name: o.company_name.clone(),
            ordered_by: o.ordered_by.clone(),
            status: o.status.clone(),
            lines: raw
                .into_iter()
                .filter_map(|line| serde_json::from_value(line).ok())
                .collect(),
            total_price: o.total_price,
            total_weight: o.total_weight,
            created_at: o.created_at,
            applied_at: o.applied_at,
            applied_by: o.applied_by.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct StockPageOut {
    pub items: Vec<StockItemOut>,
    pub price_groups: Vec<StockPriceGroupOut>,
    pub companies: Vec<StockCompanyOut>,
    pub locations: Vec<StockLocationOut>,
    pub blood_batches: Vec<BloodBagBatchOut>,
    pub blood_settings: BloodSettingsOut,
    pub blood_destructions: Vec<BloodDestructionOut>,
    pub orders: Vec<StockOrderOut>,
    /// Dernières répas flotte, la plus récente d'abord.
    pub fleet_repairs: Vec<FleetRepairOut>,
    /// Lignes de la flotte du Dispatch (véhicule, lieu, note).
    pub fleet_entries: Vec<FleetEntryOut>,
    /// Droit Stock : articles, entreprises et commandes.
    pub can_manage: bool,
}

/// Emplacements sans mise à jour depuis plus de 24 h.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct StockStaleOut {
    pub count: usize,
    pub keys: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_parsed_like_python() {
        assert_eq!(parse_days("1,5, 7,x,"), vec![1, 5, 7]);
        assert!(parse_days("").is_empty());
    }
}

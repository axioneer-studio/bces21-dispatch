//! API du BCES21 Dispatch.
//!
//! Architecture MVC : `models` (entités et SQL), `views` (DTO JSON),
//! `controllers` (handlers Axum), `routes` (endpoints), `services` (logique
//! métier et intégrations), plus la configuration, la base de données, les
//! middlewares, le temps réel et la gestion des erreurs.

pub mod app;
pub mod config;
pub mod controllers;
pub mod database;
pub mod errors;
pub mod extractors;
pub mod middleware;
pub mod models;
pub mod routes;
pub mod services;
pub mod state;
pub mod utils;
pub mod views;
pub mod websocket;

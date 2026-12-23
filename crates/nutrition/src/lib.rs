//! Nutrition: foods, the food log, body weight, the weight trend and the expenditure estimate.

use hugin_store::Migrations;

mod bls;
pub mod code;
pub mod food;
pub mod log;
pub mod off;
pub mod product;
mod record;
pub mod search;
pub mod weight;

/// `product` holds the products of Open Food Facts as they were fetched, `product_correction` what
/// the user made of them. `serving` is the size Hugin gave the portion of that name.
/// Portions and entries point to a food by its [`food::FoodId`], also to one of the BLS, which is
/// not in the database. An entry also holds the food as it was when it was logged.
pub const MIGRATIONS: Migrations = Migrations {
    module: "nutrition",
    steps: &[
        "CREATE TABLE weight_entry (
            id TEXT PRIMARY KEY,
            day TEXT NOT NULL UNIQUE,
            grams INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT",
        "CREATE TABLE own_food (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            base TEXT NOT NULL,
            kcal REAL NOT NULL,
            protein REAL NOT NULL,
            carbs REAL NOT NULL,
            fat REAL NOT NULL,
            fibre REAL,
            sugar REAL,
            salt REAL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE TABLE food_portion (
            id TEXT PRIMARY KEY,
            food TEXT NOT NULL,
            base TEXT NOT NULL,
            name TEXT NOT NULL,
            size REAL NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER,
            UNIQUE (food, base, name)
        ) STRICT;
        CREATE TABLE food_entry (
            id TEXT PRIMARY KEY,
            day TEXT NOT NULL,
            meal TEXT NOT NULL,
            food TEXT NOT NULL,
            name TEXT NOT NULL,
            base TEXT NOT NULL,
            kcal REAL NOT NULL,
            protein REAL NOT NULL,
            carbs REAL NOT NULL,
            fat REAL NOT NULL,
            fibre REAL,
            sugar REAL,
            salt REAL,
            quantity REAL NOT NULL,
            portion_name TEXT,
            portion_size REAL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE INDEX food_entry_day ON food_entry (day);
        CREATE INDEX food_entry_food ON food_entry (food, id)",
        "ALTER TABLE own_food ADD COLUMN code TEXT;
        CREATE TABLE product (
            code TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            base TEXT NOT NULL,
            kcal REAL NOT NULL,
            protein REAL NOT NULL,
            carbs REAL NOT NULL,
            fat REAL NOT NULL,
            fibre REAL,
            sugar REAL,
            salt REAL,
            serving REAL,
            is_doubtful INTEGER NOT NULL,
            fetched_at INTEGER NOT NULL
        ) STRICT;
        CREATE TABLE product_correction (
            id TEXT PRIMARY KEY,
            code TEXT NOT NULL UNIQUE,
            name TEXT NOT NULL,
            base TEXT NOT NULL,
            kcal REAL NOT NULL,
            protein REAL NOT NULL,
            carbs REAL NOT NULL,
            fat REAL NOT NULL,
            fibre REAL,
            sugar REAL,
            salt REAL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT",
    ],
};

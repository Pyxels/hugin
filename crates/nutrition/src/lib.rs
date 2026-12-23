//! Nutrition: foods, the food log, body weight, the weight trend and the expenditure estimate.

use hugin_store::Migrations;

pub mod weight;

pub const MIGRATIONS: Migrations = Migrations {
    module: "nutrition",
    steps: &["CREATE TABLE weight_entry (
            id TEXT PRIMARY KEY,
            day TEXT NOT NULL UNIQUE,
            grams INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT"],
};

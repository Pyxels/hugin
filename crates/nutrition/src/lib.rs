//! Nutrition: foods, the food log, body weight, the weight trend and the expenditure estimate.

use hugin_store::Migrations;

pub mod aim;
pub mod balance;
mod bls;
pub mod claude;
pub mod code;
pub mod days;
pub mod describe;
pub mod dish;
pub mod expenditure;
#[cfg(test)]
mod fixture;
pub mod food;
mod kept;
pub mod label;
pub mod log;
mod matching;
pub mod meals;
mod net;
pub mod off;
pub mod pace;
pub mod plan;
pub mod plate;
pub mod product;
pub mod question;
pub mod recipe;
mod record;
pub mod search;
pub mod target;
pub mod training;
pub mod typed;
#[cfg(test)]
mod update;
pub mod week;
pub mod weight;

/// `product` holds the products of Open Food Facts as they were fetched, `product_correction` what
/// the user made of them. `serving` is the size Hugin gave the portion of that name.
/// Portions and entries point to a food by its [`food::FoodId`], also to one of the BLS or one that
/// Claude estimated, which have no table. An entry also holds the food as it was when it was logged.
/// The ingredients of a recipe, for all its portions, and of an entry of a recipe, for one portion,
/// are part of it: they are replaced as a whole, and its `updated_at` and `deleted_at` count for
/// them. `gram` is how much of a portion 1 g of the recipe was when it was logged.
/// `entry_original` holds the amounts of one portion that an adjusted entry had before, until the
/// recipe gets the same change.
/// `plate_entry`, `plate_ingredient` and `plate_original` hold the same for what is on the plate and
/// not logged yet. Logging and undoing it copies the rows from one to the other.
/// `day` and `meal` are the same for every `plate_entry`: what the plate is for. None for what was put
/// there before a plate had a meal. `logged` is the entry it became in the log, which a deleted one
/// can come back from.
/// `plate_dish` is what the entries with it as `dish` are cooked to, which are all that is in the pot.
/// What is `eaten` of it is in portions, or in g if it `is_weighed`. It ends with its last entry.
/// A `recipe` that such a dish became has the `id` of the first one, and `is_cooked` until it is
/// edited.
/// `expenditure` is its course: a row holds from its day on and is never calculated again. `kg` is
/// the trend weight a weekly check proposes a target with, `is_kept` that the old target stayed.
/// `target_question` is what the check of a Monday proposed, with the numbers that led there. Its
/// `answer` is NULL until there is one, for ever if the week ended without.
/// `target` holds what a target follows from; its day and the ones after it get that target.
/// `training_day` has how many kcal more or fewer a day has for training. Those of past days stay.
/// `claude_cost` is about what the answers of Claude cost in a month such as "2026-12".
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
        "CREATE TABLE recipe (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            portions REAL NOT NULL,
            weight REAL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE TABLE recipe_ingredient (
            owner TEXT NOT NULL REFERENCES recipe (id),
            position INTEGER NOT NULL,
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
            PRIMARY KEY (owner, position)
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX recipe_ingredient_food ON recipe_ingredient (food);
        CREATE TABLE entry_ingredient (
            owner TEXT NOT NULL REFERENCES food_entry (id),
            position INTEGER NOT NULL,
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
            PRIMARY KEY (owner, position)
        ) STRICT, WITHOUT ROWID;
        CREATE TABLE entry_original (
            owner TEXT NOT NULL REFERENCES food_entry (id),
            food TEXT NOT NULL,
            base TEXT NOT NULL,
            amount REAL NOT NULL,
            PRIMARY KEY (owner, food, base)
        ) STRICT, WITHOUT ROWID;
        ALTER TABLE food_entry ADD COLUMN gram REAL",
        "CREATE TABLE food_day (
            id TEXT PRIMARY KEY,
            day TEXT NOT NULL UNIQUE,
            mark TEXT NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE TABLE expenditure (
            id TEXT PRIMARY KEY,
            day TEXT NOT NULL UNIQUE,
            kcal REAL NOT NULL,
            origin TEXT NOT NULL,
            kg REAL,
            is_kept INTEGER NOT NULL DEFAULT 0,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE TABLE target (
            id TEXT PRIMARY KEY,
            day TEXT NOT NULL UNIQUE,
            weekly_percent REAL NOT NULL,
            floor INTEGER NOT NULL,
            protein_per_kg REAL NOT NULL,
            fat_percent INTEGER NOT NULL,
            higher_days INTEGER NOT NULL,
            higher_percent INTEGER NOT NULL,
            expenditure REAL NOT NULL,
            kg REAL NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT",
        "CREATE TABLE claude_cost (month TEXT PRIMARY KEY, dollars REAL NOT NULL) STRICT",
        "CREATE TABLE training_week (
            id TEXT PRIMARY KEY,
            monday TEXT NOT NULL UNIQUE,
            answer TEXT NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE TABLE training_day (
            day TEXT PRIMARY KEY,
            kcal INTEGER NOT NULL
        ) STRICT, WITHOUT ROWID",
        "CREATE TABLE plate_entry (
            id TEXT PRIMARY KEY,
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
            gram REAL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        CREATE TABLE plate_ingredient (
            owner TEXT NOT NULL REFERENCES plate_entry (id),
            position INTEGER NOT NULL,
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
            PRIMARY KEY (owner, position)
        ) STRICT, WITHOUT ROWID;
        CREATE TABLE plate_original (
            owner TEXT NOT NULL REFERENCES plate_entry (id),
            food TEXT NOT NULL,
            base TEXT NOT NULL,
            amount REAL NOT NULL,
            PRIMARY KEY (owner, food, base)
        ) STRICT, WITHOUT ROWID",
        // Whether calories follow training is one setting for all weeks. Who accepted them for the last
        // answered one has said yes; a no was one to that week only.
        "INSERT INTO setting (key, value)
         SELECT 'calories_follow_training', 'true' FROM training_week
         WHERE deleted_at IS NULL AND answer IN ('more', 'less')
             AND monday = (SELECT max(monday) FROM training_week WHERE deleted_at IS NULL);
         DROP TABLE training_week",
        "CREATE TABLE plate_dish (
            id TEXT PRIMARY KEY,
            name TEXT,
            portions INTEGER NOT NULL,
            weight REAL,
            eaten REAL NOT NULL,
            is_weighed INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT;
        ALTER TABLE plate_entry ADD COLUMN dish TEXT REFERENCES plate_dish (id);
        ALTER TABLE plate_entry ADD COLUMN day TEXT;
        ALTER TABLE plate_entry ADD COLUMN meal TEXT;
        ALTER TABLE plate_entry ADD COLUMN logged TEXT REFERENCES food_entry (id);
        ALTER TABLE recipe ADD COLUMN is_cooked INTEGER NOT NULL DEFAULT 0",
        "CREATE TABLE target_question (
            id TEXT PRIMARY KEY,
            monday TEXT NOT NULL UNIQUE,
            eaten REAL NOT NULL,
            weekly_kg REAL NOT NULL,
            goal_kg REAL NOT NULL,
            counted INTEGER NOT NULL,
            days INTEGER NOT NULL,
            burned_before REAL NOT NULL,
            burned REAL NOT NULL,
            kcal_before INTEGER NOT NULL,
            kcal INTEGER NOT NULL,
            kcal_limit TEXT,
            answer TEXT,
            answered TEXT,
            updated_at INTEGER NOT NULL,
            deleted_at INTEGER
        ) STRICT",
    ],
};

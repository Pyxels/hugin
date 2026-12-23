//! Habits: definitions, schedules, completions and streaks.

use hugin_store::Migrations;

pub const MIGRATIONS: Migrations = Migrations {
    module: "habits",
    steps: &[],
};

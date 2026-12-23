//! Garmin Connect: the Personal API client, the sync and the imported health data.

use hugin_store::Migrations;

pub const MIGRATIONS: Migrations = Migrations {
    module: "garmin",
    steps: &[],
};

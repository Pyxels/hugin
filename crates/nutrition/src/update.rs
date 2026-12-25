//! What an update keeps, and what an export carries.

use std::path::PathBuf;

use hugin_store::{Migrations, Store, metric, setting};
use uuid::Uuid;

use crate::fixture::{Fixture, day, portion};
use crate::food::Amount;
use crate::log::{Meal, Place};
use crate::plate::{Adding, Answer};
use crate::question::Change;
use crate::recipe::{self, Ingredient};
use crate::{MIGRATIONS, balance, dish, expenditure, food, log, plan, plate, question, search};

/// The steps of tag v0.2.0, and those before the plate had a meal.
const RELEASED: usize = 6;
const WITH_PLATE: usize = 8;

/// Deleted with it.
struct File(PathBuf);

impl File {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!("hugin-food-{}", Uuid::now_v7())))
    }

    fn open(&self, steps: usize) -> Store {
        let food = Migrations {
            module: MIGRATIONS.module,
            steps: &MIGRATIONS.steps[..steps],
        };
        Store::open(&self.0, &[metric::MIGRATIONS, setting::MIGRATIONS, food]).unwrap()
    }

    fn open_new(&self) -> Store {
        self.open(MIGRATIONS.steps.len())
    }
}

impl Drop for File {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A user in the week of a question, with a recipe, eaten and on the plate.
fn filled() -> Fixture {
    let f = Fixture::checked();
    let food = food::sheet(&f.store, &f.food("Beans", 400.0))
        .unwrap()
        .unwrap()
        .food;
    let pot = recipe::Draft {
        name: "Pot".to_owned(),
        ingredients: vec![Ingredient {
            food,
            amount: portion(),
        }],
        portions: 2.0,
        weight: Some(500.0),
    };
    let pot = recipe::create(&f.store, Uuid::now_v7(), 1, &pot).unwrap();
    plate::add(&f.store, Uuid::now_v7(), 1, &pot, &portion()).unwrap();
    plate::log(&f.store, Uuid::now_v7, 1, day(21), day(21), Meal::Lunch).unwrap();
    plate::add(&f.store, Uuid::now_v7(), 1, &pot, &portion()).unwrap();
    f
}

/// Copies the rows into a database that has only the first `steps`.
fn as_before(f: &Fixture, steps: usize) -> File {
    let (new, old) = (File::new(), File::new());
    f.store.copy_to(&new.0).unwrap();
    let store = old.open(steps);
    let conn = store.conn();
    conn.pragma_update(None, "foreign_keys", false).unwrap();
    conn.execute("ATTACH ?1 AS new", [new.0.to_str().unwrap()])
        .unwrap();
    let list = |sql: &str| -> Vec<String> {
        let mut stmt = conn.prepare(sql).unwrap();
        let names = stmt.query_map((), |row| row.get(0)).unwrap();
        names.collect::<Result<_, _>>().unwrap()
    };
    let tables = "SELECT name FROM main.sqlite_schema WHERE type = 'table'
         AND name <> 'schema_step' AND name IN (SELECT name FROM new.sqlite_schema)";
    for table in list(tables) {
        let columns = format!("SELECT name FROM pragma_table_info('{table}', 'main')");
        let columns = list(&columns).join(", ");
        let copy =
            format!("INSERT INTO main.{table} ({columns}) SELECT {columns} FROM new.{table}");
        conn.execute(&copy, ()).unwrap();
    }
    old
}

/// All that a user would miss.
fn state(store: &Store) -> String {
    let days: Vec<_> = (0..22).map(|n| log::day(store, day(n)).unwrap()).collect();
    let targets: Vec<_> = (0..22)
        .map(|n| balance::target(store, day(n)).unwrap())
        .collect();
    let days = days
        .iter()
        .map(|day| (&day.totals, day.meals.each_ref().map(|m| &m.entries)));
    let days: Vec<_> = days.collect();
    let screen = plan::screen(store, day(21)).unwrap();
    let foods = search::search_mine(store, "").unwrap();
    let proposal = plan::proposal(store, day(21)).unwrap();
    format!("{days:?}{targets:?}{screen:?}{foods:?}{proposal:?}")
}

#[test]
fn an_update_keeps_food_recipes_and_targets_and_the_plate() {
    let f = filled();
    for steps in [RELEASED, WITH_PLATE] {
        let file = as_before(&f, steps);
        let store = file.open_new();
        assert_eq!(state(&store), state(&f.store), "{steps}");
        // The question stood on Today before: from now on it has its numbers.
        expenditure::catch_up(&store, Uuid::now_v7, 2, day(22)).unwrap();
        assert_eq!(
            question::open(&store, day(22)).unwrap().unwrap().eaten,
            2200
        );

        let on = plate::read(&store).unwrap();
        if steps == RELEASED {
            assert!(on.is_empty());
            continue;
        }
        assert_eq!(
            (on.place, on.totals.kcal, on.names().names),
            (None, 200.0, vec!["Pot".to_owned()])
        );
        // It belongs to the first meal that something is added for.
        let to = Place {
            day: day(22),
            meal: Meal::Dinner,
        };
        let bread = f.food("Bread", 100.0);
        assert!(
            plate::put(
                &store,
                Uuid::now_v7,
                2,
                day(22),
                to,
                &Adding::Food(&bread, &portion()),
                None
            )
            .is_err()
        );
        let again = Adding::Food(&on.entries[0].food.id, &portion());
        let put = plate::put(&store, Uuid::now_v7, 2, day(22), to, &again, None).unwrap();
        assert!(matches!(put, Answer::Done(_)));
        plate::log(&store, Uuid::now_v7, 2, day(22), to.day, to.meal).unwrap();
        assert_eq!(log::day(&store, day(22)).unwrap().totals.kcal, 400.0);
    }
}

#[test]
fn an_export_has_the_plate_with_its_dish_and_the_questions() {
    let f = filled();
    let to = Place {
        day: day(21),
        meal: Meal::Dinner,
    };
    let bread = f.food("Bread", 100.0);
    let bread = Adding::Food(&bread, &portion());
    plate::put(&f.store, Uuid::now_v7, 2, day(21), to, &bread, None).unwrap();
    let id = Uuid::now_v7();
    dish::cook(&f.store, id, 2, 3).unwrap();
    let id = id.to_string();
    dish::rename(&f.store, 2, &id, "Stew").unwrap();
    dish::weigh(&f.store, 2, &id, Some(900.0)).unwrap();
    let grams = Amount {
        quantity: 450.0,
        portion: plate::read(&f.store).unwrap().dishes[0].recipe.gram(),
    };
    dish::eat(&f.store, 2, &id, &grams).unwrap();
    plan::keep(&f.store, 2, day(22)).unwrap();
    let kept = plate::read(&f.store).unwrap();
    assert_eq!((kept.place, kept.totals.kcal), (Some(to), 150.0));

    let export = File::new();
    f.store.copy_to(&export.0).unwrap();
    let mut other = Fixture::empty_store().store;
    other.replace_with(&export.open_new()).unwrap();
    assert_eq!(plate::read(&other).unwrap(), kept);
    let changes = |store: &Store| question::changes(store, day(22)).unwrap();
    assert!(matches!(changes(&other)[0], Change::Asked(_)));
    assert_eq!(changes(&other), changes(&f.store));
}

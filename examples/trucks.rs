//! A small application with custom fields: trucks, the fields a fleet
//! manager adds to them, and the values each truck holds.
//!
//! ```sh
//! DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres cargo run --example trucks
//! ```
//!
//! It creates its tables in a schema of its own, `trucks_example`, and drops
//! it first, so it runs again from nothing.

use async_trait::async_trait;
use magic_fields::{Choice, Comparison, Definitions, Error, Field, Rules, Value, Values};
use sqlx::{Connection, PgConnection, Postgres, QueryBuilder};
use uuid::Uuid;

/// The application's definitions. A real one reads them from its tables;
/// these live in memory, which the trait allows as well.
struct Fleet(Vec<Field>);

#[async_trait]
impl Definitions for Fleet {
    async fn fields(&self, _: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<Field>, sqlx::Error> {
        Ok(self
            .0
            .iter()
            .filter(|f| ids.contains(&f.id()))
            .cloned()
            .collect())
    }
}

const SCHEMA: &str = "
    DROP SCHEMA IF EXISTS trucks_example CASCADE;
    CREATE SCHEMA trucks_example;
    SET search_path TO trucks_example;
    CREATE TABLE fields  (id uuid PRIMARY KEY, label text NOT NULL);
    CREATE TABLE options (id uuid PRIMARY KEY, field_id uuid NOT NULL REFERENCES fields, label text NOT NULL);
    CREATE TABLE drivers (id uuid PRIMARY KEY, name text NOT NULL);
    CREATE TABLE trucks  (id uuid PRIMARY KEY, name text NOT NULL);
";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("DATABASE_URL")?;
    let mut conn = PgConnection::connect(&url).await?;

    sqlx::raw_sql(SCHEMA).execute(&mut conn).await?;
    magic_fields::install(&mut conn).await?;
    sqlx::raw_sql(
        "SELECT magic_fields_create_values('truck_values', 'trucks', 'fields', 'options', '{\"driver\": \"drivers\"}')",
    )
    .execute(&mut conn)
    .await?;
    let values =
        Values::new("trucks_example.truck_values", "trucks_example.trucks").reference("driver");

    let (plate, axles, fuel, driver) = (
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
    );
    let (diesel, gas) = (Uuid::new_v4(), Uuid::new_v4());
    let fleet = Fleet(vec![
        Field::new(plate, "plate", Rules::text(10)).required(true),
        Field::new(
            axles,
            "axles",
            Rules::Integer {
                min: Some(2),
                max: Some(9),
            },
        ),
        Field::new(
            fuel,
            "fuel",
            Rules::choice([Choice::new(diesel), Choice::new(gas)]),
        ),
        Field::new(driver, "driver", Rules::reference("driver")),
    ]);
    let (truck, ana) = (Uuid::new_v4(), Uuid::new_v4());
    sqlx::raw_sql(&format!(
        "INSERT INTO fields VALUES ('{plate}', 'Plate'), ('{axles}', 'Axles'), ('{fuel}', 'Fuel'), ('{driver}', 'Driver');
         INSERT INTO options VALUES ('{diesel}', '{fuel}', 'Diesel'), ('{gas}', '{fuel}', 'LP gas');
         INSERT INTO drivers VALUES ('{ana}', 'Ana');
         INSERT INTO trucks VALUES ('{truck}', 'Unit 12');"
    ))
    .execute(&mut conn)
    .await?;

    let mut tx = conn.begin().await?;
    values
        .write(
            &mut tx,
            &fleet,
            truck,
            &[
                (plate, Some(Value::Text("ABC-123".into()))),
                (axles, Some(Value::Integer(3))),
                (fuel, Some(Value::Choice(gas))),
                (
                    driver,
                    Some(Value::Reference(magic_fields::Reference::new(
                        "driver", ana,
                    ))),
                ),
            ],
        )
        .await?;
    tx.commit().await?;

    let record = values.read(&mut conn, &fleet.0, truck).await?;
    for field in &fleet.0 {
        println!(
            "{}: {}",
            field.key(),
            serde_json::to_string(&record[&field.id()])?
        );
    }

    // Ten axles: refused, naming the field and the rule, and nothing written.
    match values
        .write(
            &mut conn,
            &fleet,
            truck,
            &[(axles, Some(Value::Integer(10)))],
        )
        .await
    {
        Err(Error::Refused(refused)) => println!("refused: {}", serde_json::to_string(&refused)?),
        other => panic!("ten axles were not refused: {other:?}"),
    }

    // The trucks with three axles or more, by plate.
    let axles_field = &fleet.0[1];
    let plate_field = &fleet.0[0];
    let mut query = QueryBuilder::<Postgres>::new("SELECT t.name FROM trucks t ");
    let by = values.push_sort_join(&mut query, "t.id", plate_field, "plate")?;
    query.push(" WHERE ");
    values.push_filter(
        &mut query,
        "t.id",
        axles_field,
        &Comparison::AtLeast(Value::Integer(3)),
    )?;
    query.push(format!(" ORDER BY {by}"));
    let names: Vec<String> = query.build_query_scalar().fetch_all(&mut conn).await?;
    println!("three axles or more: {names:?}");

    sqlx::raw_sql("DROP SCHEMA trucks_example CASCADE")
        .execute(&mut conn)
        .await?;
    Ok(())
}

//! A listing filtered by a field reads the index of its type, and a page
//! of it sorted by a field joins each record's value by the primary key:
//! the plans PostgreSQL makes, over a seeded table, say so.

use crate::common;

use common::{as_tenant, flat_field, flat_values, FlatDefinitions, FlatField};
use magic_fields::{Comparison, Definitions, Value};
use sqlx::{PgPool, Postgres, QueryBuilder};
use time::macros::{date, datetime};

const RECORDS: i32 = 4000;

#[sqlx::test]
async fn each_comparable_type_is_filtered_through_its_index(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let noise = common::tenant(&pool).await;
    let ff = |field_type, key| FlatField {
        field_type,
        key,
        max_length: Some(20),
        ..Default::default()
    };
    let cases = [
        (
            flat_field(&pool, t.id, ff("Text", "plate")).await,
            "value_text",
            "'P' || lpad(i::text, 5, '0')",
            Comparison::Greater(Value::Text("P03960".into())),
            "equipment_values_text",
        ),
        (
            flat_field(&pool, t.id, ff("Number", "hours")).await,
            "value_num",
            "i",
            Comparison::AtLeast(Value::Integer(3960)),
            "equipment_values_num",
        ),
        (
            flat_field(&pool, t.id, ff("Date", "since")).await,
            "value_date",
            "date '2020-01-01' + i::int",
            Comparison::Between(
                Value::Date(date!(2030 - 10 - 01)),
                Value::Date(date!(2030 - 12 - 31)),
            ),
            "equipment_values_date",
        ),
        (
            flat_field(&pool, t.id, ff("DateTime", "seen")).await,
            "value_ts",
            "timestamptz '2020-01-01 00:00Z' + i * interval '1 hour'",
            Comparison::Less(Value::DateTime(datetime!(2020-01-02 00:00 UTC))),
            "equipment_values_ts",
        ),
        (
            flat_field(&pool, t.id, ff("Email", "mail")).await,
            "value_text",
            "'u' || i || '@example.com'",
            Comparison::Equals(Value::Email("u17@example.com".into())),
            "equipment_values_text",
        ),
        (
            flat_field(
                &pool,
                t.id,
                FlatField {
                    decimals: true,
                    ..ff("Number", "price")
                },
            )
            .await,
            "value_num",
            "i / 100.0",
            Comparison::AtLeast(Value::Decimal("39.60".parse().unwrap())),
            "equipment_values_num",
        ),
        (
            flat_field(&pool, t.id, ff("Phone", "phone")).await,
            "value_text",
            "'555' || lpad(i::text, 7, '0')",
            Comparison::Equals(Value::Phone("5550000017".into())),
            "equipment_values_text",
        ),
        (
            flat_field(&pool, t.id, ff("Boolean", "active")).await,
            "value_bool",
            "i = 17",
            Comparison::Equals(Value::Boolean(true)),
            "equipment_values_bool",
        ),
    ];
    // The values of every field of both tenants' records, and twenty other
    // fields' besides, so that a field's rows are a small part of the table.
    let mut fillers = Vec::new();
    for i in 0..20 {
        let key: &'static str = Box::leak(format!("n{i}").into_boxed_str());
        fillers.push(flat_field(&pool, t.id, ff("Number", key)).await);
    }
    sqlx::query(
        "INSERT INTO raw.equipment (id, tenant_id, name)
         SELECT gen_random_uuid(), tenant, 'truck' FROM generate_series(1, $1), unnest($2::uuid[]) AS tenant",
    )
    .bind(RECORDS)
    .bind([t.id, noise.id])
    .execute(&pool)
    .await
    .unwrap();
    for field in &fillers {
        sqlx::query(
            "INSERT INTO raw.equipment_values (tenant_id, owner_id, field_id, value_num)
             SELECT tenant_id, id, $1, random() * 1000 FROM raw.equipment WHERE tenant_id = $2",
        )
        .bind(field)
        .bind(t.id)
        .execute(&pool)
        .await
        .unwrap();
    }
    for (field, column, expression, ..) in &cases {
        sqlx::query(&format!(
            "INSERT INTO raw.equipment_values (tenant_id, owner_id, field_id, {column})
             SELECT tenant_id, id, $1, {expression}
               FROM (SELECT tenant_id, id, row_number() OVER (PARTITION BY tenant_id ORDER BY id) AS i FROM raw.equipment) e
              WHERE tenant_id = $2"
        ))
        .bind(field)
        .bind(t.id)
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::raw_sql("ANALYZE raw.equipment; ANALYZE raw.equipment_values;")
        .execute(&pool)
        .await
        .unwrap();

    let values = flat_values();
    let mut tx = as_tenant(&pool, t.id).await;
    for (field, _, _, comparison, index) in &cases {
        let field = FlatDefinitions
            .fields(&mut tx, &[*field])
            .await
            .unwrap()
            .remove(0);
        let mut query =
            QueryBuilder::<Postgres>::new("EXPLAIN SELECT e.id FROM raw.equipment e WHERE ");
        values
            .push_filter(&mut query, "e.id", &field, comparison)
            .unwrap();
        let plan = plan_of(&mut tx, query).await;
        assert!(
            plan.contains(index),
            "{}'s filter reads {index}:\n{plan}",
            field.key()
        );

        let mut query = QueryBuilder::<Postgres>::new("EXPLAIN SELECT e.id FROM raw.equipment e ");
        let by = values
            .push_sort_join(&mut query, "e.id", &field, "sorted")
            .unwrap();
        query.push(" WHERE ");
        values
            .push_filter(&mut query, "e.id", &field, comparison)
            .unwrap();
        query.push(format!(" ORDER BY {by} LIMIT 20"));
        let plan = plan_of(&mut tx, query).await;
        assert!(
            plan.contains(index) && plan.contains("equipment_values_pkey"),
            "{}'s filtered page reads {index}, and its sort the primary key:\n{plan}",
            field.key()
        );

        let mut rows = QueryBuilder::<Postgres>::new("SELECT count(*) FROM raw.equipment e WHERE ");
        values
            .push_filter(&mut rows, "e.id", &field, comparison)
            .unwrap();
        let n: i64 = rows.build_query_scalar().fetch_one(&mut *tx).await.unwrap();
        assert!(
            n > 0 && n < 100,
            "{}: {n} rows, the comparison is selective",
            field.key()
        );
    }
}

async fn plan_of(conn: &mut sqlx::PgConnection, mut query: QueryBuilder<'_, Postgres>) -> String {
    let plan: Vec<String> = query.build_query_scalar().fetch_all(conn).await.unwrap();
    plan.join("\n")
}

#[sqlx::test]
async fn set_and_unset_and_the_types_that_do_not_order(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let ff = |field_type, key| FlatField {
        field_type,
        key,
        ..Default::default()
    };
    let active = flat_field(&pool, t.id, ff("Boolean", "active")).await;
    let size = flat_field(&pool, t.id, ff("List", "size")).await;
    let small = common::flat_option(&pool, t.id, size, false).await;
    let other = common::id();
    common::equipment(&pool, t.id, other).await;
    let values = flat_values();
    let mut tx = as_tenant(&pool, t.id).await;
    values
        .write(
            &mut tx,
            &FlatDefinitions,
            t.equipment,
            &[
                (active, Some(Value::Boolean(true))),
                (size, Some(Value::Choice(small))),
            ],
        )
        .await
        .unwrap();
    let fields = FlatDefinitions
        .fields(&mut tx, &[active, size])
        .await
        .unwrap();
    let (active, size) = if fields[0].key() == "active" {
        (&fields[0], &fields[1])
    } else {
        (&fields[1], &fields[0])
    };

    for (field, comparison, expected) in [
        (
            active,
            Comparison::Equals(Value::Boolean(true)),
            vec![t.equipment],
        ),
        (active, Comparison::Set, vec![t.equipment]),
        (active, Comparison::Unset, vec![other]),
        (
            size,
            Comparison::Equals(Value::Choice(small)),
            vec![t.equipment],
        ),
    ] {
        let mut query = QueryBuilder::<Postgres>::new("SELECT e.id FROM raw.equipment e WHERE ");
        values
            .push_filter(&mut query, "e.id", field, &comparison)
            .unwrap();
        let ids: Vec<uuid::Uuid> = query
            .build_query_scalar()
            .fetch_all(&mut *tx)
            .await
            .unwrap();
        assert_eq!(ids, expected, "{} {comparison:?}", field.key());
    }

    let mut query = QueryBuilder::<Postgres>::new("");
    assert!(values
        .push_filter(
            &mut query,
            "e.id",
            active,
            &Comparison::Greater(Value::Boolean(false))
        )
        .is_err());
    assert!(values
        .push_filter(
            &mut query,
            "e.id",
            size,
            &Comparison::Equals(Value::Boolean(true))
        )
        .is_err());
    assert!(
        values
            .push_sort_join(&mut query, "e.id", size, "s")
            .is_err(),
        "a choice sorts by the application's order"
    );
    assert!(values
        .push_sort_join(&mut query, "e.id", active, "s")
        .is_ok());
}

#[sqlx::test]
async fn each_ordered_type_and_boolean_sorts_its_records(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let ff = |field_type, key| FlatField {
        field_type,
        key,
        max_length: Some(20),
        ..Default::default()
    };
    let records = [t.equipment, common::id(), common::id(), common::id()];
    for record in &records[1..] {
        common::equipment(&pool, t.id, *record).await;
    }
    let decimal = FlatField {
        decimals: true,
        ..ff("Number", "price")
    };
    // Each field's values for the first three records, in their order; the
    // fourth holds none and sorts last.
    let cases = [
        (
            ff("Text", "plate"),
            [
                Value::Text("A".into()),
                Value::Text("B".into()),
                Value::Text("C".into()),
            ],
        ),
        (
            ff("Number", "hours"),
            [Value::Integer(-5), Value::Integer(2), Value::Integer(10)],
        ),
        (
            decimal,
            ["0.5", "1.25", "10"].map(|d| Value::Decimal(d.parse().unwrap())),
        ),
        (
            ff("Date", "since"),
            [
                date!(2020 - 01 - 01),
                date!(2021 - 06 - 01),
                date!(2030 - 01 - 01),
            ]
            .map(Value::Date),
        ),
        (
            ff("DateTime", "seen"),
            [
                datetime!(2020-01-01 00:00 UTC),
                datetime!(2020-01-01 00:00 -01:00),
                datetime!(2020-01-02 00:00 UTC),
            ]
            .map(Value::DateTime),
        ),
        (
            ff("Email", "mail"),
            ["a@x.io", "b@x.io", "c@x.io"].map(|m| Value::Email(m.into())),
        ),
        (
            ff("Phone", "phone"),
            ["5551000", "5552000", "5553000"].map(|p| Value::Phone(p.into())),
        ),
    ];
    let values = flat_values();
    for (flat, held) in cases {
        let key = flat.key;
        let field = flat_field(&pool, t.id, flat).await;
        // Written in reverse, so the order is the sort's, not the rows'.
        let mut tx = as_tenant(&pool, t.id).await;
        for (record, value) in records[..3].iter().zip(held).rev() {
            values
                .write(&mut tx, &FlatDefinitions, *record, &[(field, Some(value))])
                .await
                .unwrap();
        }
        assert_eq!(
            sorted(&mut tx, &values, field, &records).await,
            records,
            "{key}"
        );
    }

    let active = flat_field(&pool, t.id, ff("Boolean", "active")).await;
    let mut tx = as_tenant(&pool, t.id).await;
    for (record, value) in [(records[1], true), (records[0], false)] {
        values
            .write(
                &mut tx,
                &FlatDefinitions,
                record,
                &[(active, Some(Value::Boolean(value)))],
            )
            .await
            .unwrap();
    }
    let order = sorted(&mut tx, &values, active, &records).await;
    assert_eq!(
        order[..2],
        [records[0], records[1]],
        "false, then true, then none"
    );
}

/// The records of `among` sorted by `field`, those with no value last.
async fn sorted(
    tx: &mut sqlx::PgConnection,
    values: &magic_fields::Values,
    field: uuid::Uuid,
    among: &[uuid::Uuid],
) -> Vec<uuid::Uuid> {
    let field = FlatDefinitions
        .fields(tx, &[field])
        .await
        .unwrap()
        .remove(0);
    let mut query = QueryBuilder::<Postgres>::new("SELECT e.id FROM raw.equipment e ");
    let by = values
        .push_sort_join(&mut query, "e.id", &field, "s")
        .unwrap();
    query.push(" WHERE e.id = ANY(").push_bind(among.to_vec());
    query.push(format!(") ORDER BY {by} NULLS LAST, e.id"));
    query.build_query_scalar().fetch_all(tx).await.unwrap()
}

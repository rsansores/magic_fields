//! Reading and writing values, as the application's role, under its row
//! security, triggers and columns.

mod common;

use common::{as_tenant, flat_field, flat_option, flat_values, FlatDefinitions, FlatField};
use magic_fields::{Error, Reference, Rule, Value};
use rust_decimal::Decimal;
use sqlx::PgPool;
use time::macros::{date, datetime};
use uuid::Uuid;

fn ff(field_type: &str, key: &'static str) -> FlatField<'static> {
    FlatField {
        field_type: Box::leak(field_type.to_owned().into_boxed_str()),
        key,
        max_length: (field_type == "Text").then_some(20),
        ..Default::default()
    }
}

async fn count(pool: &PgPool, owner: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM raw.equipment_values WHERE owner_id = $1")
        .bind(owner)
        .fetch_one(pool)
        .await
        .unwrap()
}

fn refused(e: Error) -> Vec<(String, Rule)> {
    match e {
        Error::Refused(all) => all
            .into_iter()
            .map(|r| (r.field().to_owned(), r.rule().clone()))
            .collect(),
        e => panic!("not refused: {e}"),
    }
}

#[sqlx::test]
async fn every_type_is_written_and_read_back(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let list = flat_field(&pool, t.id, ff("List", "size")).await;
    let small = flat_option(&pool, t.id, list, false).await;
    let multi = flat_field(
        &pool,
        t.id,
        FlatField {
            multi_value: true,
            ..ff("List", "tags")
        },
    )
    .await;
    let (a, b) = (
        flat_option(&pool, t.id, multi, false).await,
        flat_option(&pool, t.id, multi, false).await,
    );
    let mut written = vec![
        (
            flat_field(&pool, t.id, ff("Text", "plate")).await,
            Value::Text("ABC-123".into()),
        ),
        (
            flat_field(&pool, t.id, ff("Number", "hours")).await,
            Value::Integer(-9_007_199_254_740_991),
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
            Value::Decimal("1234.50".parse().unwrap()),
        ),
        (
            flat_field(&pool, t.id, ff("Boolean", "active")).await,
            Value::Boolean(false),
        ),
        (
            flat_field(&pool, t.id, ff("Date", "since")).await,
            Value::Date(date!(2026 - 02 - 28)),
        ),
        (
            flat_field(&pool, t.id, ff("DateTime", "seen")).await,
            Value::DateTime(datetime!(2026-12-15 09:30:00.123_456 -6)),
        ),
        (
            flat_field(&pool, t.id, ff("Email", "mail")).await,
            Value::Email("ana@example.com".into()),
        ),
        (
            flat_field(&pool, t.id, ff("Phone", "phone")).await,
            Value::Phone("+52 999 123 4567".into()),
        ),
        (list, Value::Choice(small)),
        (multi, Value::MultiChoice(vec![b, a])),
        (
            flat_field(
                &pool,
                t.id,
                FlatField {
                    reference_kind: Some("user"),
                    ..ff("Reference", "driver")
                },
            )
            .await,
            Value::Reference(Reference::new("user", t.user)),
        ),
        (
            flat_field(
                &pool,
                t.id,
                FlatField {
                    reference_kind: Some("file"),
                    ..ff("Reference", "photo")
                },
            )
            .await,
            Value::Reference(Reference::new("file", t.file)),
        ),
    ];
    let values = flat_values();
    let mut tx = as_tenant(&pool, t.id).await;
    let changes: Vec<(Uuid, Option<Value>)> =
        written.iter().map(|(f, v)| (*f, Some(v.clone()))).collect();
    values
        .write(&mut tx, &FlatDefinitions, t.equipment, &changes)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let mut tx = as_tenant(&pool, t.id).await;
    let ids: Vec<Uuid> = written.iter().map(|(f, _)| *f).collect();
    let fields = magic_fields::Definitions::fields(&FlatDefinitions, &mut tx, &ids)
        .await
        .unwrap();
    let record = values.read(&mut tx, &fields, t.equipment).await.unwrap();
    written.sort_by_key(|(f, _)| *f);
    let read: Vec<(Uuid, Value)> = record.into_iter().collect();
    assert_eq!(read, written);
    assert_eq!(
        count(&pool, t.equipment).await,
        13,
        "a row per value, a multiple choice a row per option"
    );
}

#[sqlx::test]
async fn many_records_are_read_in_one_statement(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let hours = flat_field(&pool, t.id, ff("Number", "hours")).await;
    let values = flat_values();
    let others: Vec<Uuid> = (0..3).map(|_| common::id()).collect();
    for (i, owner) in others.iter().enumerate() {
        common::equipment(&pool, t.id, *owner).await;
        let mut tx = as_tenant(&pool, t.id).await;
        values
            .write(
                &mut tx,
                &FlatDefinitions,
                *owner,
                &[(hours, Some(Value::Integer(i as i64)))],
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    let mut tx = as_tenant(&pool, t.id).await;
    let fields = magic_fields::Definitions::fields(&FlatDefinitions, &mut tx, &[hours])
        .await
        .unwrap();
    let mut asked = others.clone();
    asked.push(t.equipment);
    let many = values.read_many(&mut tx, &fields, &asked).await.unwrap();
    assert_eq!(many.len(), 3, "a record with no value is not in the map");
    for (i, owner) in others.iter().enumerate() {
        assert_eq!(many[owner][&hours], Value::Integer(i as i64));
    }
}

#[sqlx::test]
async fn a_value_is_upserted_and_a_multiple_choice_replaced(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let hours = flat_field(&pool, t.id, ff("Number", "hours")).await;
    let tags = flat_field(
        &pool,
        t.id,
        FlatField {
            multi_value: true,
            ..ff("List", "tags")
        },
    )
    .await;
    let mut options = Vec::new();
    for _ in 0..3 {
        options.push(flat_option(&pool, t.id, tags, false).await);
    }
    let values = flat_values();
    let write = |changes: Vec<(Uuid, Option<Value>)>| {
        let (pool, values) = (pool.clone(), values.clone());
        async move {
            let mut tx = as_tenant(&pool, t.id).await;
            values
                .write(&mut tx, &FlatDefinitions, t.equipment, &changes)
                .await
                .unwrap();
            tx.commit().await.unwrap();
        }
    };
    write(vec![
        (hours, Some(Value::Integer(1))),
        (tags, Some(Value::MultiChoice(options.clone()))),
    ])
    .await;
    write(vec![
        (hours, Some(Value::Integer(2))),
        (tags, Some(Value::MultiChoice(vec![options[2], options[0]]))),
    ])
    .await;

    let mut tx = as_tenant(&pool, t.id).await;
    let fields = magic_fields::Definitions::fields(&FlatDefinitions, &mut tx, &[hours, tags])
        .await
        .unwrap();
    let record = values.read(&mut tx, &fields, t.equipment).await.unwrap();
    assert_eq!(record[&hours], Value::Integer(2));
    assert_eq!(
        record[&tags],
        Value::MultiChoice(vec![options[2], options[0]]),
        "in the order chosen"
    );
    drop(tx);
    assert_eq!(count(&pool, t.equipment).await, 3);
    let ops: Vec<String> = sqlx::query_scalar("SELECT op FROM raw.audit ORDER BY id")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        ops,
        ["INSERT", "INSERT", "INSERT", "INSERT", "UPDATE", "UPDATE", "UPDATE", "DELETE"],
        "a changed value is an update, an option no longer chosen a delete"
    );

    write(vec![(hours, None), (tags, None)]).await;
    assert_eq!(count(&pool, t.equipment).await, 0, "cleared");
}

#[sqlx::test]
async fn every_refusal_is_answered_and_nothing_written(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let plate = flat_field(
        &pool,
        t.id,
        FlatField {
            required: true,
            regexp: Some("^[A-Z]+$"),
            ..ff("Text", "plate")
        },
    )
    .await;
    let hours = flat_field(&pool, t.id, ff("Number", "hours")).await;
    let mail = flat_field(&pool, t.id, ff("Email", "mail")).await;
    let values = flat_values();
    let mut tx = as_tenant(&pool, t.id).await;
    let e = values
        .write(
            &mut tx,
            &FlatDefinitions,
            t.equipment,
            &[
                (plate, Some(Value::Text("abc".into()))),
                (hours, Some(Value::Integer(3))),
                (mail, Some(Value::Text("ana@example.com".into()))),
            ],
        )
        .await
        .unwrap_err();
    assert_eq!(
        refused(e),
        [
            ("plate".to_owned(), Rule::Pattern),
            (
                "mail".to_owned(),
                Rule::WrongType {
                    expected: magic_fields::FieldType::Email,
                    got: magic_fields::FieldType::Text
                }
            ),
        ]
    );
    tx.commit().await.unwrap();
    assert_eq!(
        count(&pool, t.equipment).await,
        0,
        "not even the value that passed"
    );

    let mut tx = as_tenant(&pool, t.id).await;
    let e = values
        .write(&mut tx, &FlatDefinitions, t.equipment, &[(plate, None)])
        .await
        .unwrap_err();
    assert_eq!(
        refused(e),
        [("plate".to_owned(), Rule::Required)],
        "a required field is not cleared"
    );
}

#[sqlx::test]
async fn a_reference_to_a_row_not_there_is_the_fields_refusal(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let other = common::tenant(&pool).await;
    let driver = flat_field(
        &pool,
        t.id,
        FlatField {
            reference_kind: Some("user"),
            ..ff("Reference", "driver")
        },
    )
    .await;
    let hours = flat_field(&pool, t.id, ff("Number", "hours")).await;
    let values = flat_values();
    for nobody in [common::id(), other.user] {
        let mut tx = as_tenant(&pool, t.id).await;
        values
            .write(
                &mut tx,
                &FlatDefinitions,
                t.equipment,
                &[(hours, Some(Value::Integer(1)))],
            )
            .await
            .unwrap();
        let e = values
            .write(
                &mut tx,
                &FlatDefinitions,
                t.equipment,
                &[(
                    driver,
                    Some(Value::Reference(Reference::new("user", nobody))),
                )],
            )
            .await
            .unwrap_err();
        assert_eq!(
            refused(e),
            [("driver".to_owned(), Rule::ReferenceNotFound)],
            "another tenant's user is none"
        );
        tx.commit().await.expect("the caller's transaction goes on");
        assert_eq!(count(&pool, t.equipment).await, 1);
    }
}

#[sqlx::test]
async fn an_archived_option_is_kept_where_held_and_refused_elsewhere(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let size = flat_field(&pool, t.id, ff("List", "size")).await;
    let old = flat_option(&pool, t.id, size, false).await;
    let values = flat_values();
    let mut tx = as_tenant(&pool, t.id).await;
    values
        .write(
            &mut tx,
            &FlatDefinitions,
            t.equipment,
            &[(size, Some(Value::Choice(old)))],
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();
    sqlx::query("UPDATE raw.custom_options SET archived_at = now() WHERE id = $1")
        .bind(old)
        .execute(&pool)
        .await
        .unwrap();

    let mut tx = as_tenant(&pool, t.id).await;
    values
        .write(
            &mut tx,
            &FlatDefinitions,
            t.equipment,
            &[(size, Some(Value::Choice(old)))],
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let second = common::id();
    common::equipment(&pool, t.id, second).await;
    let mut tx = as_tenant(&pool, t.id).await;
    let e = values
        .write(
            &mut tx,
            &FlatDefinitions,
            second,
            &[(size, Some(Value::Choice(old)))],
        )
        .await
        .unwrap_err();
    assert_eq!(
        refused(e),
        [("size".to_owned(), Rule::ArchivedChoice { id: old })]
    );
}

#[sqlx::test]
async fn what_is_not_there_is_said(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let other = common::tenant(&pool).await;
    let hours = flat_field(&pool, t.id, ff("Number", "hours")).await;
    let theirs = flat_field(&pool, other.id, ff("Number", "hours")).await;
    let values = flat_values();
    let one = Some(Value::Integer(1));

    let mut tx = as_tenant(&pool, t.id).await;
    let e = values
        .write(
            &mut tx,
            &FlatDefinitions,
            other.equipment,
            &[(hours, one.clone())],
        )
        .await
        .unwrap_err();
    assert!(
        matches!(e, Error::OwnerNotFound(id) if id == other.equipment),
        "another tenant's record: {e}"
    );
    drop(tx);
    let mut tx = as_tenant(&pool, t.id).await;
    let e = values
        .write(
            &mut tx,
            &FlatDefinitions,
            t.equipment,
            &[(theirs, one.clone())],
        )
        .await
        .unwrap_err();
    assert!(
        matches!(e, Error::UnknownField(id) if id == theirs),
        "another tenant's field: {e}"
    );
    let e = values
        .write(
            &mut tx,
            &FlatDefinitions,
            t.equipment,
            &[(hours, one.clone()), (hours, None)],
        )
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Repeated(id) if id == hours));
}

#[sqlx::test]
async fn row_security_hides_another_tenants_values(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let hours = flat_field(&pool, t.id, ff("Number", "hours")).await;
    let values = flat_values();
    let mut tx = as_tenant(&pool, t.id).await;
    values
        .write(
            &mut tx,
            &FlatDefinitions,
            t.equipment,
            &[(hours, Some(Value::Integer(5)))],
        )
        .await
        .unwrap();
    let fields = magic_fields::Definitions::fields(&FlatDefinitions, &mut tx, &[hours])
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let other = common::tenant(&pool).await;
    let mut tx = as_tenant(&pool, other.id).await;
    let record = values.read(&mut tx, &fields, t.equipment).await.unwrap();
    assert!(record.is_empty());
    let tenant: Uuid = sqlx::query_scalar("SELECT tenant_id FROM raw.audit")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(tenant, t.id, "the leading column is copied from the record");
}

#[sqlx::test]
async fn a_type_changed_under_its_values_is_said(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let hours = flat_field(
        &pool,
        t.id,
        FlatField {
            decimals: true,
            ..ff("Number", "hours")
        },
    )
    .await;
    let values = flat_values();
    let mut tx = as_tenant(&pool, t.id).await;
    values
        .write(
            &mut tx,
            &FlatDefinitions,
            t.equipment,
            &[(hours, Some(Value::Decimal(Decimal::new(15, 1))))],
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();
    sqlx::query("UPDATE raw.custom_fields SET field_type = 'Date', decimals = false WHERE id = $1")
        .bind(hours)
        .execute(&pool)
        .await
        .unwrap();
    let mut tx = as_tenant(&pool, t.id).await;
    let fields = magic_fields::Definitions::fields(&FlatDefinitions, &mut tx, &[hours])
        .await
        .unwrap();
    let e = values
        .read(&mut tx, &fields, t.equipment)
        .await
        .unwrap_err();
    assert!(
        matches!(e, Error::Stored { ref field, .. } if field == "hours"),
        "{e}"
    );
}

#[sqlx::test]
async fn a_versioned_host_fits(pool: PgPool) {
    common::versioned(&pool).await;
    let (v1, v2, signed, rated, person, execution) = (
        common::id(),
        common::id(),
        common::id(),
        common::id(),
        common::id(),
        common::id(),
    );
    sqlx::raw_sql(&format!(
        "INSERT INTO activity_versions VALUES ('{v1}'), ('{v2}');
         INSERT INTO activity_fields VALUES ('{signed}', 'signed_by', 'Signature', 'person'),
                                            ('{rated}', 'rating', 'Number', NULL);
         INSERT INTO activity_version_fields VALUES
             ('{v1}', '{signed}', 'Signed by', true, NULL, NULL),
             ('{v2}', '{signed}', 'Signature (optional)', false, NULL, NULL),
             ('{v1}', '{rated}', 'Rating', false, 1, 5),
             ('{v2}', '{rated}', 'Rating', false, 1, 10);
         INSERT INTO people VALUES ('{person}');
         INSERT INTO activity_executions VALUES ('{execution}', '{v2}');"
    ))
    .execute(&pool)
    .await
    .unwrap();
    let values = common::versioned_values();
    let mut conn = pool.acquire().await.unwrap();
    let signature = Value::Reference(Reference::new("person", person));

    let e = values
        .write(
            &mut conn,
            &common::Version(v1),
            execution,
            &[(signed, None), (rated, Some(Value::Integer(7)))],
        )
        .await
        .unwrap_err();
    assert_eq!(
        refused(e),
        [
            ("signed_by".to_owned(), Rule::Required),
            (
                "rating".to_owned(),
                Rule::TooLarge {
                    max: Value::Integer(5)
                }
            )
        ],
        "version 1 says so"
    );
    values
        .write(
            &mut conn,
            &common::Version(v2),
            execution,
            &[
                (signed, Some(signature.clone())),
                (rated, Some(Value::Integer(7))),
            ],
        )
        .await
        .unwrap();
    let fields =
        magic_fields::Definitions::fields(&common::Version(v2), &mut conn, &[signed, rated])
            .await
            .unwrap();
    let record = values.read(&mut conn, &fields, execution).await.unwrap();
    assert_eq!(record[&signed], signature);
    assert_eq!(record[&rated], Value::Integer(7));
    values
        .write(
            &mut conn,
            &common::Version(v2),
            execution,
            &[(signed, None)],
        )
        .await
        .unwrap();
}

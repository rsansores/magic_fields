//! Reading and writing values, as the application's role, under its row
//! security, triggers and columns.

use crate::common;

use common::{as_tenant, flat_field, flat_option, flat_values, FlatDefinitions, FlatField};
use magic_fields::{
    Choice, Comparison, Definitions, Error, Field, Reference, Rule, Rules, Value, Values,
};
use rust_decimal::Decimal;
use sqlx::PgPool;
use sqlx::{Postgres, QueryBuilder};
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

#[sqlx::test]
async fn what_the_database_cannot_hold_is_refused_not_failed(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let plate = flat_field(&pool, t.id, ff("Text", "plate")).await;
    let mail = flat_field(&pool, t.id, ff("Email", "mail")).await;
    let since = flat_field(&pool, t.id, ff("Date", "since")).await;
    let values = flat_values();
    let mut tx = as_tenant(&pool, t.id).await;
    let e = values
        .write(
            &mut tx,
            &FlatDefinitions,
            t.equipment,
            &[
                (plate, Some(Value::Text("a\0b".into()))),
                (mail, Some(Value::Email("a\0@b.c".into()))),
                (since, Some(Value::Date(date!(-5000 - 01 - 01)))),
            ],
        )
        .await
        .unwrap_err();
    let mut rules = refused(e);
    rules.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        rules,
        [
            ("mail".to_owned(), Rule::NulCharacter),
            ("plate".to_owned(), Rule::NulCharacter),
            (
                "since".to_owned(),
                Rule::TooSmall {
                    min: Value::Date(magic_fields::MIN_DATE)
                }
            ),
        ]
    );

    let fields = FlatDefinitions
        .fields(&mut tx, &[plate, since])
        .await
        .unwrap();
    for (field, comparison) in fields.iter().map(|f| {
        let c = if f.key() == "plate" {
            Comparison::Equals(Value::Text("a\0b".into()))
        } else {
            Comparison::Less(Value::Date(date!(-5000 - 01 - 01)))
        };
        (f, c)
    }) {
        let mut query = QueryBuilder::<Postgres>::new("SELECT e.id FROM raw.equipment e WHERE ");
        assert!(
            values
                .push_filter(&mut query, "e.id", field, &comparison)
                .is_err(),
            "{} is not compared with what the database cannot hold",
            field.key()
        );
    }
}

#[sqlx::test]
async fn a_type_changed_under_its_values_is_written_over_and_cleared(pool: PgPool) {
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
            &[(hours, Some(Value::Integer(15)))],
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();
    sqlx::query(
        "UPDATE raw.custom_fields SET field_type = 'List', multi_value = true WHERE id = $1",
    )
    .bind(hours)
    .execute(&pool)
    .await
    .unwrap();
    let option = flat_option(&pool, t.id, hours, false).await;

    let mut tx = as_tenant(&pool, t.id).await;
    values
        .write(
            &mut tx,
            &FlatDefinitions,
            t.equipment,
            &[(hours, Some(Value::MultiChoice(vec![option])))],
        )
        .await
        .unwrap();
    let fields = FlatDefinitions.fields(&mut tx, &[hours]).await.unwrap();
    let record = values.read(&mut tx, &fields, t.equipment).await.unwrap();
    assert_eq!(record[&hours], Value::MultiChoice(vec![option]));
    tx.commit().await.unwrap();

    sqlx::query(
        "UPDATE raw.custom_fields SET field_type = 'Date', multi_value = false WHERE id = $1",
    )
    .bind(hours)
    .execute(&pool)
    .await
    .unwrap();
    let mut tx = as_tenant(&pool, t.id).await;
    values
        .write(&mut tx, &FlatDefinitions, t.equipment, &[(hours, None)])
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(count(&pool, t.equipment).await, 0);
}

/// Definitions held in memory, whatever the table of definitions says.
struct InMemory(Vec<Field>);

#[async_trait::async_trait]
impl Definitions for InMemory {
    async fn fields(
        &self,
        _: &mut sqlx::PgConnection,
        ids: &[Uuid],
    ) -> Result<Vec<Field>, sqlx::Error> {
        Ok(self
            .0
            .iter()
            .filter(|f| ids.contains(&f.id()))
            .cloned()
            .collect())
    }
}

#[sqlx::test]
async fn the_field_a_foreign_key_refuses_is_named_among_several(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    sqlx::raw_sql(
        "SELECT magic_fields_create_values('raw.equipment_ref_values_of_the_longest_name', \
         'raw.equipment', 'raw.custom_fields', 'raw.custom_options', \
         '{\"signed_by_one\": \"raw.users\"}', ARRAY['tenant_id'])",
    )
    .execute(&pool)
    .await
    .unwrap();
    let values = Values::new(
        "raw.equipment_ref_values_of_the_longest_name",
        "raw.equipment",
    )
    .leading(["tenant_id"])
    .reference("signed_by_one");
    let (plate, signer, size) = (
        flat_field(&pool, t.id, ff("Text", "plate")).await,
        flat_field(&pool, t.id, ff("Reference", "signer")).await,
        flat_field(&pool, t.id, ff("List", "size")).await,
    );
    let (ghost, gone) = (common::id(), common::id());
    let definitions = InMemory(vec![
        Field::new(plate, "plate", Rules::text(20)),
        Field::new(signer, "signer", Rules::reference("signed_by_one")),
        Field::new(size, "size", Rules::choice([Choice::new(gone)])),
        Field::new(ghost, "ghost", Rules::Boolean),
    ]);
    let plate_value = (plate, Some(Value::Text("ABC-123".into())));
    let dangling = (
        signer,
        Some(Value::Reference(Reference::new(
            "signed_by_one",
            common::id(),
        ))),
    );
    let gone_size = (size, Some(Value::Choice(gone)));
    let cases: [(Vec<_>, &[&str]); 4] = [
        (
            vec![
                plate_value.clone(),
                (
                    signer,
                    Some(Value::Reference(Reference::new("signed_by_one", t.user))),
                ),
            ],
            &[],
        ),
        (vec![plate_value.clone(), dangling.clone()], &["signer"]),
        (vec![plate_value.clone(), gone_size.clone()], &["size"]),
        (
            vec![plate_value.clone(), dangling, gone_size],
            &["signer", "size"],
        ),
    ];
    for (changes, keys) in cases {
        let mut tx = pool.begin().await.unwrap();
        let written = values
            .write(&mut tx, &definitions, t.equipment, &changes)
            .await;
        if keys.is_empty() {
            written.unwrap();
        } else {
            let expected: Vec<_> = keys
                .iter()
                .map(|key| ((*key).to_owned(), Rule::ReferenceNotFound))
                .collect();
            assert_eq!(refused(written.unwrap_err()), expected);
        }
    }

    let mut tx = pool.begin().await.unwrap();
    let e = values
        .write(
            &mut tx,
            &definitions,
            t.equipment,
            &[plate_value, (ghost, Some(Value::Boolean(true)))],
        )
        .await
        .unwrap_err();
    assert!(matches!(e, Error::UnknownField(id) if id == ghost), "{e}");
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM raw.equipment_ref_values_of_the_longest_name")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    assert_eq!(n, 0, "nothing of a refused write is written");
}

#[sqlx::test]
async fn several_references_are_written_replaced_filtered_and_refused(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let photos = flat_field(
        &pool,
        t.id,
        FlatField {
            reference_kind: Some("file"),
            max_values: Some(3),
            ..ff("Reference", "photos")
        },
    )
    .await;
    let mut files = vec![t.file];
    for _ in 0..3 {
        let file = common::id();
        sqlx::query("INSERT INTO raw.files (id, tenant_id) VALUES ($1, $2)")
            .bind(file)
            .bind(t.id)
            .execute(&pool)
            .await
            .unwrap();
        files.push(file);
    }
    let of = |ids: &[Uuid]| {
        Value::MultiReference(ids.iter().map(|id| Reference::new("file", *id)).collect())
    };
    let values = flat_values();
    let write = |value: Option<Value>| {
        let (pool, values) = (pool.clone(), values.clone());
        async move {
            let mut tx = as_tenant(&pool, t.id).await;
            let written = values
                .write(&mut tx, &FlatDefinitions, t.equipment, &[(photos, value)])
                .await;
            tx.commit().await.unwrap();
            written
        }
    };
    let read = || {
        let (pool, values) = (pool.clone(), values.clone());
        async move {
            let mut tx = as_tenant(&pool, t.id).await;
            let fields = magic_fields::Definitions::fields(&FlatDefinitions, &mut tx, &[photos])
                .await
                .unwrap();
            values
                .read(&mut tx, &fields, t.equipment)
                .await
                .unwrap()
                .remove(&photos)
        }
    };

    write(Some(of(&files[..3]))).await.unwrap();
    assert_eq!(read().await, Some(of(&files[..3])), "in their order");
    assert_eq!(count(&pool, t.equipment).await, 3, "a row per reference");

    write(Some(of(&[files[3], files[0]]))).await.unwrap();
    assert_eq!(read().await, Some(of(&[files[3], files[0]])));
    assert_eq!(
        count(&pool, t.equipment).await,
        2,
        "what is no longer held is deleted"
    );

    let e = write(Some(of(&files))).await.unwrap_err();
    assert_eq!(
        refused(e),
        [("photos".to_owned(), Rule::TooManyReferences { max: 3 })]
    );
    let e = write(Some(of(&[files[1], common::id()])))
        .await
        .unwrap_err();
    assert_eq!(
        refused(e),
        [("photos".to_owned(), Rule::ReferenceNotFound)],
        "a row not there is the field's refusal"
    );
    assert_eq!(
        read().await,
        Some(of(&[files[3], files[0]])),
        "nothing written"
    );

    let (other, bare) = (common::id(), common::id());
    common::equipment(&pool, t.id, other).await;
    common::equipment(&pool, t.id, bare).await;
    let mut tx = as_tenant(&pool, t.id).await;
    values
        .write(
            &mut tx,
            &FlatDefinitions,
            other,
            &[(photos, Some(of(&[files[1]])))],
        )
        .await
        .unwrap();
    let fields = magic_fields::Definitions::fields(&FlatDefinitions, &mut tx, &[photos])
        .await
        .unwrap();
    let mut expected = [
        (
            Comparison::Equals(Value::Reference(Reference::new("file", files[0]))),
            vec![t.equipment],
        ),
        (
            Comparison::Equals(Value::Reference(Reference::new("file", files[1]))),
            vec![other],
        ),
        (Comparison::Set, vec![t.equipment, other]),
        (Comparison::Unset, vec![bare]),
    ];
    for (comparison, ids) in &mut expected {
        let mut query = QueryBuilder::<Postgres>::new("SELECT e.id FROM raw.equipment e WHERE ");
        values
            .push_filter(&mut query, "e.id", &fields[0], comparison)
            .unwrap();
        let mut found: Vec<Uuid> = query
            .build_query_scalar()
            .fetch_all(&mut *tx)
            .await
            .unwrap();
        found.sort();
        ids.sort();
        assert_eq!(&found, ids, "{comparison:?}");
    }
    let mut query = QueryBuilder::<Postgres>::new("");
    for refused in [
        Comparison::Equals(Value::Reference(Reference::new("user", files[0]))),
        Comparison::Equals(of(&[files[0]])),
        Comparison::Greater(Value::Reference(Reference::new("file", files[0]))),
    ] {
        assert!(
            values
                .push_filter(&mut query, "e.id", &fields[0], &refused)
                .is_err(),
            "{refused:?}"
        );
    }
    assert!(
        values
            .push_sort_join(&mut query, "e.id", &fields[0], "s")
            .is_err(),
        "several references do not sort"
    );
    tx.commit().await.unwrap();

    write(None).await.unwrap();
    assert_eq!(count(&pool, t.equipment).await, 0, "cleared");
}

#[sqlx::test]
async fn a_text_is_found_inside_another_and_read_as_one(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let plate = flat_field(&pool, t.id, ff("Text", "plate")).await;
    let mail = flat_field(&pool, t.id, ff("Email", "mail")).await;
    let hours = flat_field(&pool, t.id, ff("Number", "hours")).await;
    let (underscored, bare) = (common::id(), common::id());
    for id in [underscored, bare] {
        common::equipment(&pool, t.id, id).await;
    }
    let values = flat_values();
    let mut tx = as_tenant(&pool, t.id).await;
    for (owner, changes) in [
        (
            t.equipment,
            vec![
                (plate, Some(Value::Text("ABC-100%x".into()))),
                (mail, Some(Value::Email("ana@example.com".into()))),
            ],
        ),
        (
            underscored,
            vec![(plate, Some(Value::Text("abd_1".into())))],
        ),
    ] {
        values
            .write(&mut tx, &FlatDefinitions, owner, &changes)
            .await
            .unwrap();
    }
    tx.commit().await.unwrap();
    // Another tenant's text that holds every part searched: row security
    // keeps it out.
    let other = common::tenant(&pool).await;
    let theirs = flat_field(&pool, other.id, ff("Text", "plate")).await;
    let mut tx = as_tenant(&pool, other.id).await;
    values
        .write(
            &mut tx,
            &FlatDefinitions,
            other.equipment,
            &[(theirs, Some(Value::Text("abc-100%x abd_1".into())))],
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let mut tx = as_tenant(&pool, t.id).await;
    let fields =
        magic_fields::Definitions::fields(&FlatDefinitions, &mut tx, &[plate, mail, hours])
            .await
            .unwrap();
    let field = |id: Uuid| fields.iter().find(|f| f.id() == id).unwrap();
    for (of, part, mut expected) in [
        (plate, "bc-", vec![t.equipment]),
        (plate, "100%", vec![t.equipment]),
        (plate, "%", vec![t.equipment]),
        (plate, "_", vec![underscored]),
        (plate, "D_1", vec![underscored]),
        (plate, "c-1", vec![t.equipment]),
        (plate, "", vec![t.equipment, underscored]),
        (plate, "xyz", vec![]),
        (mail, "EXAMPLE", vec![t.equipment]),
    ] {
        let mut query = QueryBuilder::<Postgres>::new("SELECT e.id FROM raw.equipment e WHERE ");
        values
            .push_filter(
                &mut query,
                "e.id",
                field(of),
                &Comparison::Contains(part.into()),
            )
            .unwrap();
        let mut found: Vec<Uuid> = query
            .build_query_scalar()
            .fetch_all(&mut *tx)
            .await
            .unwrap();
        found.sort();
        expected.sort();
        assert_eq!(found, expected, "{part:?}");
    }
    let mut query = QueryBuilder::<Postgres>::new("");
    for (of, part) in [(hours, "1"), (plate, "a\0b")] {
        assert!(
            values
                .push_filter(
                    &mut query,
                    "e.id",
                    field(of),
                    &Comparison::Contains(part.into())
                )
                .is_err(),
            "{part:?}"
        );
    }

    let mut query = QueryBuilder::<Postgres>::new("SELECT e.id, ");
    values.push_text(&mut query, "e.id", field(plate)).unwrap();
    query.push(" FROM raw.equipment e ORDER BY 2 NULLS LAST");
    let read: Vec<(Uuid, Option<String>)> =
        query.build_query_as().fetch_all(&mut *tx).await.unwrap();
    assert_eq!(
        read,
        [
            (t.equipment, Some("ABC-100%x".to_owned())),
            (underscored, Some("abd_1".to_owned())),
            (bare, None),
        ],
        "each record's text, none for none, another tenant's not read"
    );
    assert!(values.push_text(&mut query, "e.id", field(hours)).is_err());
}

#[sqlx::test]
async fn what_a_record_holds_and_how_many_hold_an_option_are_said(pool: PgPool) {
    common::flat(&pool).await;
    let t = common::tenant(&pool).await;
    let size = flat_field(&pool, t.id, ff("List", "size")).await;
    let tags = flat_field(
        &pool,
        t.id,
        FlatField {
            multi_value: true,
            ..ff("List", "tags")
        },
    )
    .await;
    let hours = flat_field(&pool, t.id, ff("Number", "hours")).await;
    let option = |field| flat_option(&pool, t.id, field, false);
    let (small, large, unused) = (option(size).await, option(size).await, option(size).await);
    let (red, blue) = (option(tags).await, option(tags).await);
    let (second, third) = (common::id(), common::id());
    for id in [second, third] {
        common::equipment(&pool, t.id, id).await;
    }
    let values = flat_values();
    let mut tx = as_tenant(&pool, t.id).await;
    for (owner, changes) in [
        (
            t.equipment,
            vec![
                (size, Some(Value::Choice(small))),
                (tags, Some(Value::MultiChoice(vec![red, blue]))),
                (hours, Some(Value::Integer(3))),
            ],
        ),
        (
            second,
            vec![
                (size, Some(Value::Choice(small))),
                (tags, Some(Value::MultiChoice(vec![blue]))),
            ],
        ),
        (third, vec![(size, Some(Value::Choice(large)))]),
    ] {
        values
            .write(&mut tx, &FlatDefinitions, owner, &changes)
            .await
            .unwrap();
    }

    let counts = values.count_choices(&mut tx, size).await.unwrap();
    assert_eq!(counts.len(), 2, "an option no record holds is not counted");
    assert_eq!((counts[&small], counts[&large]), (2, 1));
    assert!(!counts.contains_key(&unused));
    let counts = values.count_choices(&mut tx, tags).await.unwrap();
    assert_eq!(
        (counts[&red], counts[&blue]),
        (1, 2),
        "a record each, not a row"
    );
    assert!(values
        .count_choices(&mut tx, hours)
        .await
        .unwrap()
        .is_empty());

    assert!(values.holds(&mut tx, t.equipment, tags).await.unwrap());
    assert!(values.holds(&mut tx, t.equipment, hours).await.unwrap());
    assert!(!values.holds(&mut tx, third, tags).await.unwrap());
    assert!(!values.holds(&mut tx, third, hours).await.unwrap());
    tx.commit().await.unwrap();

    let other = common::tenant(&pool).await;
    let mut tx = as_tenant(&pool, other.id).await;
    assert!(
        values
            .count_choices(&mut tx, size)
            .await
            .unwrap()
            .is_empty(),
        "another tenant counts none of them"
    );
    assert!(!values.holds(&mut tx, t.equipment, size).await.unwrap());
}

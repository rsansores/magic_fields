//! What `magic_fields_create_values` creates, read from the catalogue.

use crate::common;

use sqlx::PgPool;

async fn strings(pool: &PgPool, sql: &str) -> Vec<String> {
    sqlx::query_scalar(sql).fetch_all(pool).await.unwrap()
}

#[sqlx::test]
async fn installing_creates_functions_and_no_table(pool: PgPool) {
    let relations = "SELECT count(*) FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
                      WHERE n.nspname NOT IN ('pg_catalog', 'information_schema', 'pg_toast')";
    let before: i64 = sqlx::query_scalar(relations)
        .fetch_one(&pool)
        .await
        .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    magic_fields::install(&mut conn).await.unwrap();
    magic_fields::install(&mut conn).await.unwrap();
    let after: i64 = sqlx::query_scalar(relations)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(before, after, "no table, view, index or sequence");
    let schemas = strings(
        &pool,
        "SELECT nspname::text FROM pg_namespace WHERE nspname LIKE 'magic%'",
    )
    .await;
    assert!(schemas.is_empty(), "no schema");
    let functions = strings(
        &pool,
        "SELECT proname::text FROM pg_proc WHERE proname LIKE 'magic_fields%' ORDER BY 1",
    )
    .await;
    assert_eq!(
        functions,
        ["magic_fields_column_type", "magic_fields_create_values"]
    );
}

#[sqlx::test]
async fn the_table_has_a_column_per_type_typed_as_its_keys(pool: PgPool) {
    common::flat(&pool).await;
    let columns = strings(
        &pool,
        "SELECT attname || ' ' || format_type(atttypid, atttypmod) || CASE WHEN attnotnull THEN ' not null' ELSE '' END
           FROM pg_attribute WHERE attrelid = 'raw.equipment_values'::regclass AND attnum > 0
          ORDER BY attnum",
    )
    .await;
    assert_eq!(
        columns,
        [
            "tenant_id uuid not null",
            "owner_id uuid not null",
            "field_id uuid not null",
            "ordinal smallint not null",
            "value_text text",
            "value_num numeric",
            "value_date date",
            "value_ts timestamp with time zone",
            "value_bool boolean",
            "value_option_id uuid",
            "value_file_id uuid",
            "value_user_id uuid",
            "updated_at timestamp with time zone not null",
        ]
    );
}

#[sqlx::test]
async fn every_foreign_key_is_led_by_the_leading_columns(pool: PgPool) {
    common::flat(&pool).await;
    let keys = strings(
        &pool,
        "SELECT conname || ': ' || pg_get_constraintdef(oid) FROM pg_constraint
          WHERE conrelid = 'raw.equipment_values'::regclass AND contype = 'f' ORDER BY conname",
    )
    .await;
    assert_eq!(
        keys,
        [
            "equipment_values_field_fkey: FOREIGN KEY (tenant_id, field_id) REFERENCES raw.custom_fields(tenant_id, id)",
            "equipment_values_option_fkey: FOREIGN KEY (tenant_id, value_option_id) REFERENCES raw.custom_options(tenant_id, id)",
            "equipment_values_owner_fkey: FOREIGN KEY (tenant_id, owner_id) REFERENCES raw.equipment(tenant_id, id) ON DELETE CASCADE",
            "equipment_values_ref_file_fkey: FOREIGN KEY (tenant_id, value_file_id) REFERENCES raw.files(tenant_id, id)",
            "equipment_values_ref_user_fkey: FOREIGN KEY (tenant_id, value_user_id) REFERENCES raw.users(tenant_id, id)",
        ]
    );
}

#[sqlx::test]
async fn exactly_one_value_is_set_per_row(pool: PgPool) {
    common::flat(&pool).await;
    let check: String = sqlx::query_scalar(
        "SELECT pg_get_constraintdef(oid) FROM pg_constraint WHERE conname = 'equipment_values_one_value_check'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        check,
        "CHECK ((num_nonnulls(value_text, value_num, value_date, value_ts, value_bool, value_option_id, value_file_id, value_user_id) = 1))"
    );
    let t = common::tenant(&pool).await;
    let field = common::flat_field(
        &pool,
        t.id,
        common::FlatField {
            field_type: "Text",
            key: "k",
            max_length: Some(9),
            ..Default::default()
        },
    )
    .await;
    for values in ["NULL, NULL", "'a', 1"] {
        let insert = format!(
            "INSERT INTO raw.equipment_values (tenant_id, owner_id, field_id, value_text, value_num)
             VALUES ($1, $2, $3, {values})"
        );
        let e = sqlx::query(&insert)
            .bind(t.id)
            .bind(t.equipment)
            .bind(field)
            .execute(&pool)
            .await
            .unwrap_err();
        assert_eq!(
            e.as_database_error().unwrap().constraint(),
            Some("equipment_values_one_value_check")
        );
    }
}

#[sqlx::test]
async fn a_partial_index_per_type_led_by_the_leading_columns(pool: PgPool) {
    common::flat(&pool).await;
    let indexes = strings(
        &pool,
        "SELECT pg_get_indexdef(indexrelid) FROM pg_index
          WHERE indrelid = 'raw.equipment_values'::regclass ORDER BY 1",
    )
    .await;
    let partial = |name: &str, column: &str| {
        format!(
            "CREATE INDEX equipment_values_{name} ON raw.equipment_values USING btree (tenant_id, field_id, {column}) WHERE ({column} IS NOT NULL)"
        )
    };
    let mut expected = vec![
        partial("bool", "value_bool"),
        partial("date", "value_date"),
        partial("num", "value_num"),
        partial("option", "value_option_id"),
        partial("ref_file", "value_file_id"),
        partial("ref_user", "value_user_id"),
        partial("text", "value_text"),
        partial("ts", "value_ts"),
        "CREATE UNIQUE INDEX equipment_values_pkey ON raw.equipment_values USING btree (owner_id, field_id, ordinal)".to_owned(),
    ];
    expected.sort();
    assert_eq!(indexes, expected);
}

#[sqlx::test]
async fn a_host_with_no_leading_column_gets_none(pool: PgPool) {
    common::versioned(&pool).await;
    let keys = strings(
        &pool,
        "SELECT pg_get_constraintdef(oid) FROM pg_constraint
          WHERE conrelid = 'activity_answers'::regclass AND contype = 'f' ORDER BY conname",
    )
    .await;
    assert_eq!(
        keys[0],
        "FOREIGN KEY (field_id) REFERENCES activity_fields(id)"
    );
    let index: String =
        sqlx::query_scalar("SELECT pg_get_indexdef('activity_answers_num'::regclass)")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(
        index.ends_with("(field_id, value_num) WHERE (value_num IS NOT NULL)"),
        "{index}"
    );
}

#[sqlx::test]
async fn what_cannot_be_created_is_refused_naming_why(pool: PgPool) {
    common::flat(&pool).await;
    let call = |args: &str| format!("SELECT magic_fields_create_values({args})");
    for (args, why) in [
        ("'Bad-Name', 'raw.equipment', 'raw.custom_fields', 'raw.custom_options'", "is no table name"),
        (
            "'a_table_of_values_whose_name_is_far_too_long', 'raw.equipment', 'raw.custom_fields', 'raw.custom_options'",
            "at most 40 characters",
        ),
        (
            "'v', 'raw.equipment', 'raw.custom_fields', 'raw.custom_options', '{}', ARRAY['region_id']",
            "raw.equipment has no column region_id",
        ),
        (
            "'v', 'raw.equipment', 'raw.custom_fields', 'raw.custom_options', '{\"User\": \"raw.users\"}'",
            "User is no kind of reference",
        ),
        ("'v', 'raw.nothing', 'raw.custom_fields', 'raw.custom_options'", "does not exist"),
        (
            "'equipment_ref_values_of_the_longest_name', 'raw.equipment', 'raw.custom_fields', \
             'raw.custom_options', '{\"signed_by_one_\": \"raw.users\"}', ARRAY['tenant_id']",
            "longer than 63 characters",
        ),
    ] {
        let e = sqlx::raw_sql(&call(args)).execute(&pool).await.unwrap_err();
        assert!(e.to_string().contains(why), "{args}: {e}");
    }
}

#[test]
fn the_sql_file_is_the_crates() {
    let file = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/sql/postgres/magic_fields.sql"
    ))
    .unwrap();
    assert_eq!(file, magic_fields::SQL);
}

#[sqlx::test]
async fn the_longest_name_and_kind_name_every_constraint_whole(pool: PgPool) {
    common::flat(&pool).await;
    sqlx::raw_sql(
        "SELECT magic_fields_create_values('raw.equipment_ref_values_of_the_longest_name', \
         'raw.equipment', 'raw.custom_fields', 'raw.custom_options', \
         '{\"signed_by_one\": \"raw.users\"}', ARRAY['tenant_id'])",
    )
    .execute(&pool)
    .await
    .unwrap();
    let constraints = strings(
        &pool,
        "SELECT conname::text FROM pg_constraint
          WHERE conrelid = 'raw.equipment_ref_values_of_the_longest_name'::regclass AND contype = 'f'
          ORDER BY 1",
    )
    .await;
    assert_eq!(
        constraints,
        [
            "equipment_ref_values_of_the_longest_name_field_fkey",
            "equipment_ref_values_of_the_longest_name_option_fkey",
            "equipment_ref_values_of_the_longest_name_owner_fkey",
            "equipment_ref_values_of_the_longest_name_ref_signed_by_one_fkey",
        ]
    );
}

#[test]
#[should_panic(expected = "declared twice")]
fn a_kind_of_reference_is_declared_once() {
    let _ = magic_fields::Values::new("v", "o")
        .reference("user")
        .reference("user");
}

#[test]
#[should_panic(expected = "no kind of reference")]
fn a_kind_whose_foreign_key_would_be_cut_is_refused() {
    let _ = magic_fields::Values::new("equipment_ref_values_of_the_longest_name", "o")
        .reference("signed_by_one_");
}

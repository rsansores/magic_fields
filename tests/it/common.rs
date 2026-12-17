//! The two hosts the tests run against, and their definitions read through
//! the crate's trait.

use async_trait::async_trait;
use magic_fields::{Choice, Definitions, Field, Pattern, Rules, Values};
use sqlx::{PgConnection, PgPool, Row};
use uuid::Uuid;

pub fn id() -> Uuid {
    Uuid::new_v4()
}

/// The host shaped like G4S Evolution (`tests/fixtures/flat.sql`).
pub async fn flat(pool: &PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    magic_fields::install(&mut conn).await.unwrap();
    sqlx::raw_sql(include_str!("../fixtures/flat.sql"))
        .execute(&mut *conn)
        .await
        .unwrap();
}

/// Its table of values, declared as the fixture created it.
pub fn flat_values() -> Values {
    Values::new("raw.equipment_values", "raw.equipment")
        .leading(["tenant_id"])
        .reference("file")
        .reference("user")
}

/// A transaction as the application's role, scoped to `tenant` by its row
/// security.
pub async fn as_tenant(pool: &PgPool, tenant: Uuid) -> sqlx::Transaction<'static, sqlx::Postgres> {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SELECT set_config('host.tenant', $1, true)")
        .bind(tenant.to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("SET LOCAL ROLE magic_fields_host")
        .execute(&mut *tx)
        .await
        .unwrap();
    tx
}

/// A tenant with one record of equipment, one user and one file.
pub struct Tenant {
    pub id: Uuid,
    pub equipment: Uuid,
    pub user: Uuid,
    pub file: Uuid,
}

pub async fn tenant(pool: &PgPool) -> Tenant {
    let t = Tenant {
        id: id(),
        equipment: id(),
        user: id(),
        file: id(),
    };
    sqlx::query(
        "INSERT INTO raw.tenants VALUES ($1);
         ",
    )
    .bind(t.id)
    .execute(pool)
    .await
    .unwrap();
    for (table, row) in [("raw.users", t.user), ("raw.files", t.file)] {
        sqlx::query(&format!(
            "INSERT INTO {table} (id, tenant_id) VALUES ($1, $2)"
        ))
        .bind(row)
        .bind(t.id)
        .execute(pool)
        .await
        .unwrap();
    }
    equipment(pool, t.id, t.equipment).await;
    t
}

pub async fn equipment(pool: &PgPool, tenant: Uuid, id: Uuid) {
    sqlx::query("INSERT INTO raw.equipment (id, tenant_id, name) VALUES ($1, $2, 'truck')")
        .bind(id)
        .bind(tenant)
        .execute(pool)
        .await
        .unwrap();
}

/// A field of the flat host, as its row says.
#[derive(Default)]
pub struct FlatField<'a> {
    pub field_type: &'a str,
    pub key: &'a str,
    pub required: bool,
    pub regexp: Option<&'a str>,
    pub min_length: Option<i32>,
    pub max_length: Option<i32>,
    pub decimals: bool,
    pub multi_value: bool,
    pub reference_kind: Option<&'a str>,
    pub max_values: Option<i16>,
}

pub async fn flat_field(pool: &PgPool, tenant: Uuid, f: FlatField<'_>) -> Uuid {
    let field = id();
    sqlx::query(
        "INSERT INTO raw.custom_fields (id, tenant_id, key, field_type, regexp, min_length,
             max_length, is_required, position, decimals, multi_value, reference_kind, max_values)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8,
                 (SELECT count(*) + 1 FROM raw.custom_fields WHERE tenant_id = $2), $9, $10, $11, $12)",
    )
    .bind(field)
    .bind(tenant)
    .bind(f.key)
    .bind(f.field_type)
    .bind(f.regexp)
    .bind(f.min_length)
    .bind(f.max_length)
    .bind(f.required)
    .bind(f.decimals)
    .bind(f.multi_value)
    .bind(f.reference_kind)
    .bind(f.max_values)
    .execute(pool)
    .await
    .unwrap();
    field
}

pub async fn flat_option(pool: &PgPool, tenant: Uuid, field: Uuid, archived: bool) -> Uuid {
    let option = id();
    sqlx::query(
        "INSERT INTO raw.custom_options (id, tenant_id, custom_field_id, value, archived_at)
         VALUES ($1, $2, $3, $1::text, CASE WHEN $4 THEN now() END)",
    )
    .bind(option)
    .bind(tenant)
    .bind(field)
    .bind(archived)
    .execute(pool)
    .await
    .unwrap();
    option
}

/// The flat host's definitions: a row of `raw.custom_fields` each, its
/// options from `raw.custom_options`, read under the caller's row security.
pub struct FlatDefinitions;

#[async_trait]
impl Definitions for FlatDefinitions {
    async fn fields(
        &self,
        conn: &mut PgConnection,
        ids: &[Uuid],
    ) -> Result<Vec<Field>, sqlx::Error> {
        let rows = sqlx::query(
            "SELECT f.id, f.key, f.field_type, f.regexp, f.min_length, f.max_length, f.is_required,
                    f.decimals, f.multi_value, f.reference_kind, f.max_values,
                    coalesce(array_agg(o.id ORDER BY o.position) FILTER (WHERE o.id IS NOT NULL), '{}') AS options,
                    coalesce(array_agg(o.archived_at IS NOT NULL ORDER BY o.position)
                        FILTER (WHERE o.id IS NOT NULL), '{}') AS archived
               FROM raw.custom_fields f
               LEFT JOIN raw.custom_options o ON o.custom_field_id = f.id
              WHERE f.id = ANY($1)
              GROUP BY f.id",
        )
        .bind(ids)
        .fetch_all(conn)
        .await?;
        rows.into_iter()
            .map(|row| {
                let options: Vec<Uuid> = row.try_get("options")?;
                let archived: Vec<bool> = row.try_get("archived")?;
                let choices = options.into_iter().zip(archived).map(|(id, a)| {
                    if a {
                        Choice::archived(id)
                    } else {
                        Choice::new(id)
                    }
                });
                let rules = match row.try_get::<String, _>("field_type")?.as_str() {
                    "Text" => Rules::Text {
                        min_length: row
                            .try_get::<Option<i32>, _>("min_length")?
                            .map(|n| n as u32),
                        max_length: row
                            .try_get::<Option<i32>, _>("max_length")?
                            .map(|n| n as u32),
                        pattern: row
                            .try_get::<Option<String>, _>("regexp")?
                            .map(|p| Pattern::new(&p).expect("checked when the field was written")),
                    },
                    "Number" if row.try_get("decimals")? => Rules::decimal(),
                    "Number" => Rules::integer(),
                    "Date" => Rules::Date {
                        min: None,
                        max: None,
                    },
                    "DateTime" => Rules::DateTime {
                        min: None,
                        max: None,
                    },
                    "Boolean" => Rules::Boolean,
                    "Email" => Rules::Email,
                    "Phone" => Rules::Phone,
                    "List" if row.try_get("multi_value")? => Rules::multi_choice(choices),
                    "List" => Rules::choice(choices),
                    "Reference" => {
                        let kind = row.try_get::<String, _>("reference_kind")?;
                        match row.try_get::<Option<i16>, _>("max_values")? {
                            Some(max) => Rules::multi_reference(kind, max as u32),
                            None => Rules::reference(kind),
                        }
                    }
                    other => unreachable!("{other}"),
                };
                Ok(
                    Field::new(row.try_get("id")?, row.try_get::<String, _>("key")?, rules)
                        .required(row.try_get("is_required")?),
                )
            })
            .collect()
    }
}

/// The host shaped like Task-it's activities (`tests/fixtures/versioned.sql`).
pub async fn versioned(pool: &PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    magic_fields::install(&mut conn).await.unwrap();
    sqlx::raw_sql(include_str!("../fixtures/versioned.sql"))
        .execute(&mut *conn)
        .await
        .unwrap();
}

pub fn versioned_values() -> Values {
    Values::new("activity_answers", "activity_executions").reference("person")
}

/// A version of a template's definitions: what it says of each field.
pub struct Version(pub Uuid);

#[async_trait]
impl Definitions for Version {
    async fn fields(
        &self,
        conn: &mut PgConnection,
        ids: &[Uuid],
    ) -> Result<Vec<Field>, sqlx::Error> {
        let rows = sqlx::query(
            "SELECT f.id, f.key, f.field_type, f.reference_kind, v.required, v.min_value, v.max_value,
                    coalesce(array_agg(o.id) FILTER (WHERE o.id IS NOT NULL), '{}') AS options,
                    coalesce(array_agg(o.archived_at IS NOT NULL) FILTER (WHERE o.id IS NOT NULL), '{}') AS archived
               FROM activity_version_fields v
               JOIN activity_fields f ON f.id = v.field_id
               LEFT JOIN activity_field_options o ON o.field_id = f.id
              WHERE v.version_id = $1 AND f.id = ANY($2)
              GROUP BY f.id, v.required, v.min_value, v.max_value",
        )
        .bind(self.0)
        .bind(ids)
        .fetch_all(conn)
        .await?;
        rows.into_iter()
            .map(|row| {
                let options: Vec<Uuid> = row.try_get("options")?;
                let archived: Vec<bool> = row.try_get("archived")?;
                let choices = options.into_iter().zip(archived).map(|(id, a)| {
                    if a {
                        Choice::archived(id)
                    } else {
                        Choice::new(id)
                    }
                });
                let rules = match row.try_get::<String, _>("field_type")?.as_str() {
                    "Number" => Rules::Integer {
                        min: row.try_get("min_value")?,
                        max: row.try_get("max_value")?,
                    },
                    "Text" => Rules::text(200),
                    "MultiChoice" => Rules::multi_choice(choices),
                    "Signature" => Rules::reference(row.try_get::<String, _>("reference_kind")?),
                    other => unreachable!("{other}"),
                };
                Ok(
                    Field::new(row.try_get("id")?, row.try_get::<String, _>("key")?, rules)
                        .required(row.try_get("required")?),
                )
            })
            .collect()
    }
}

//! The SQL an application installs.

use sqlx::PgConnection;

/// The SQL of the functions the application calls from its migrations:
/// `magic_fields_create_values` creates a table of values
/// ([`Values`](crate::Values)), and `magic_fields_column_type` is its
/// helper. The file is [`sql/postgres/magic_fields.sql`](https://github.com/rsansores/magic_fields/blob/main/sql/postgres/magic_fields.sql);
/// running it again replaces the functions and changes no table.
///
/// An application with SQL migrations copies the file into one; a test of
/// it can hold the copy to this constant.
///
/// ```
/// assert!(magic_fields::SQL.contains("FUNCTION magic_fields_create_values("));
/// ```
pub const SQL: &str = include_str!("../sql/postgres/magic_fields.sql");

/// Runs [`SQL`] on `conn`: the functions, created or replaced.
///
/// ```no_run
/// # async fn run(conn: &mut sqlx::PgConnection) -> Result<(), sqlx::Error> {
/// magic_fields::install(conn).await?;
/// sqlx::raw_sql(
///     "SELECT magic_fields_create_values('equipment_values', 'equipment', 'fields', 'options', \
///      '{\"user\": \"users\"}', ARRAY['tenant_id'])",
/// )
/// .execute(&mut *conn)
/// .await?;
/// # Ok(())
/// # }
/// ```
pub async fn install(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::raw_sql(SQL).execute(conn).await.map(|_| ())
}

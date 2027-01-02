//! A table of values: where the values of one kind of record live, read
//! and written.

use std::collections::{BTreeMap, HashMap};

use async_trait::async_trait;
use rust_decimal::Decimal;
use sqlx::{postgres::PgRow, Acquire, PgConnection, Row};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::{Error, Field, Refused, Rule, Rules, Value};

/// The values one record holds, by the id of their field.
///
/// ```
/// use magic_fields::{Record, Value};
/// use uuid::Uuid;
///
/// let mut truck = Record::new();
/// truck.insert(Uuid::nil(), Value::Text("ABC-123".into()));
/// assert_eq!(truck[&Uuid::nil()], Value::Text("ABC-123".into()));
/// ```
pub type Record = BTreeMap<Uuid, Value>;

/// Where the application keeps its definitions: the crate reads the fields
/// it is asked to write through it.
///
/// The definitions are the application's — their table, labels, order and
/// versions — and an implementation reads them as it keeps them and builds
/// a [`Field`] of each, its options among its [`Rules`]. It reads on the
/// connection it is handed, so in the same transaction, and under the same
/// row security, as the write.
///
/// ```
/// use async_trait::async_trait;
/// use magic_fields::{Definitions, Field, Rules};
/// use sqlx::PgConnection;
/// use uuid::Uuid;
///
/// /// Every field is a text of 100 characters, for the example's sake.
/// struct Texts;
///
/// #[async_trait]
/// impl Definitions for Texts {
///     async fn fields(&self, conn: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<Field>, sqlx::Error> {
///         let rows: Vec<(Uuid, String)> =
///             sqlx::query_as("SELECT id, key FROM fields WHERE id = ANY($1)")
///                 .bind(ids)
///                 .fetch_all(conn)
///                 .await?;
///         Ok(rows.into_iter().map(|(id, key)| Field::new(id, key, Rules::text(100))).collect())
///     }
/// }
/// ```
#[async_trait]
pub trait Definitions: Send + Sync {
    /// The fields of these ids that there are; an id that is no field's is
    /// left out.
    async fn fields(
        &self,
        conn: &mut PgConnection,
        ids: &[Uuid],
    ) -> Result<Vec<Field>, sqlx::Error>;
}

/// The table of the values of one kind of record, as
/// `magic_fields_create_values` created it ([`install`](crate::install)).
///
/// It is declared as it was created: the table, the records' table, their
/// key column, the leading columns, and the kinds of reference. The values
/// of a field are one row each — a multiple choice one per option, several
/// references one per row referenced — in
/// the column of its type, keyed by the record (`owner_id`), the field
/// (`field_id`) and their order (`ordinal`).
///
/// Every read and write takes a `&mut PgConnection` — a transaction's
/// derefs to one — so the application's row security and triggers apply to
/// them as to its own statements. A write copies the leading columns from
/// the record's row.
///
/// # Panics
///
/// A name that is not a lower-case identifier (`[a-z_][a-z0-9_]*`, a
/// table's optionally after its schema and a dot) panics: names are the
/// application's code, never its input.
///
/// ```
/// use magic_fields::Values;
///
/// let values = Values::new("raw.equipment_values", "raw.equipment")
///     .leading(["tenant_id"])
///     .reference("user")
///     .reference("file");
/// assert_eq!(values.table(), "raw.equipment_values");
/// ```
#[derive(Clone, Debug)]
pub struct Values {
    table: String,
    name: String,
    quoted: String,
    owner: String,
    key: String,
    leading: Vec<String>,
    references: Vec<String>,
}

impl Values {
    /// The values in `table` of the records of `owner`, keyed by `id`.
    pub fn new(table: &str, owner: &str) -> Self {
        Self {
            table: table.to_owned(),
            name: table.rsplit('.').next().unwrap_or(table).to_owned(),
            quoted: qualified(table),
            owner: qualified(owner),
            key: ident("key", "id"),
            leading: Vec::new(),
            references: Vec::new(),
        }
    }

    /// The records' key column (and the definitions', the options' and the
    /// referenced tables'), when it is not `id`.
    #[must_use]
    pub fn key(mut self, column: &str) -> Self {
        self.key = ident("key", column);
        self
    }

    /// The leading columns the table was created with, in their order.
    #[must_use]
    pub fn leading<'a>(mut self, columns: impl IntoIterator<Item = &'a str>) -> Self {
        self.leading = columns
            .into_iter()
            .map(|c| ident("leading column", c))
            .collect();
        self
    }

    /// A kind of reference the table was created with.
    ///
    /// # Panics
    ///
    /// A kind declared twice panics, as does one the table could not have
    /// been created with: more than [`MAX_KIND`](crate::MAX_KIND)
    /// characters, or a foreign key `<table>_ref_<kind>_fkey` longer than
    /// PostgreSQL's 63.
    #[must_use]
    pub fn reference(mut self, kind: &str) -> Self {
        let valid = kind.len() <= crate::MAX_KIND
            && kind.starts_with(|c: char| c.is_ascii_lowercase())
            && self.name.len() + kind.len() + "_ref__fkey".len() <= 63;
        assert!(
            valid,
            "magic_fields: `{kind}` is no kind of reference of {}",
            self.table
        );
        assert!(
            !self.references.iter().any(|k| k == kind),
            "magic_fields: `{kind}` is declared twice"
        );
        ident("kind of reference", kind);
        self.references.push(kind.to_owned());
        self
    }

    /// The table's name, as given.
    pub fn table(&self) -> &str {
        &self.table
    }

    /// The values one record holds for `fields`; a field it holds no value
    /// for is not in the record.
    ///
    /// ```no_run
    /// # use magic_fields::{Field, Values};
    /// # async fn run(conn: &mut sqlx::PgConnection, values: Values, fields: Vec<Field>, id: uuid::Uuid) -> Result<(), magic_fields::Error> {
    /// let record = values.read(conn, &fields, id).await?;
    /// for (field, value) in &record {
    ///     println!("{field}: {}", serde_json::to_string(value).unwrap());
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn read(
        &self,
        conn: &mut PgConnection,
        fields: &[Field],
        owner: Uuid,
    ) -> Result<Record, Error> {
        let mut many = self.read_many(conn, fields, &[owner]).await?;
        Ok(many.remove(&owner).unwrap_or_default())
    }

    /// The values of many records for `fields`, in one statement — a page
    /// of a listing; a record that holds none is not in the map.
    pub async fn read_many(
        &self,
        conn: &mut PgConnection,
        fields: &[Field],
        owners: &[Uuid],
    ) -> Result<HashMap<Uuid, Record>, Error> {
        self.rows(conn, fields, owners, false).await
    }

    /// The values of `owners` for `fields`; `lenient`, a row a field's
    /// type no longer reads is left out rather than refused.
    async fn rows(
        &self,
        conn: &mut PgConnection,
        fields: &[Field],
        owners: &[Uuid],
        lenient: bool,
    ) -> Result<HashMap<Uuid, Record>, Error> {
        let by_id: HashMap<Uuid, &Field> = fields.iter().map(|f| (f.id(), f)).collect();
        let ids: Vec<Uuid> = by_id.keys().copied().collect();
        let rows = sqlx::query(&format!(
            "SELECT owner_id, field_id, {} FROM {} \
             WHERE owner_id = ANY($1) AND field_id = ANY($2) \
             ORDER BY owner_id, field_id, ordinal",
            self.value_columns(),
            self.quoted
        ))
        .bind(owners)
        .bind(&ids)
        .fetch_all(&mut *conn)
        .await?;

        let mut records: HashMap<Uuid, Record> = HashMap::new();
        for row in rows {
            let owner: Uuid = row.try_get(0)?;
            let field = by_id[&row.try_get::<Uuid, _>(1)?];
            let read = match self.decode(&row, field) {
                Err(Error::Stored { .. }) if lenient => continue,
                read => read?,
            };
            let record = records.entry(owner).or_default();
            match (record.get_mut(&field.id()), read) {
                (Some(Value::MultiChoice(held)), Value::MultiChoice(more)) => held.extend(more),
                (Some(Value::MultiReference(held)), Value::MultiReference(more)) => {
                    held.extend(more)
                }
                (_, read) => {
                    record.insert(field.id(), read);
                }
            }
        }
        Ok(records)
    }

    /// Whether the record `owner` holds a value for the field `field`.
    ///
    /// ```no_run
    /// # async fn run(conn: &mut sqlx::PgConnection, values: magic_fields::Values, truck: uuid::Uuid, plate: uuid::Uuid) -> Result<(), magic_fields::Error> {
    /// if !values.holds(conn, truck, plate).await? {
    ///     // Fill it in from elsewhere.
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn holds(
        &self,
        conn: &mut PgConnection,
        owner: Uuid,
        field: Uuid,
    ) -> Result<bool, Error> {
        Ok(sqlx::query_scalar(&format!(
            "SELECT EXISTS (SELECT 1 FROM {} WHERE owner_id = $1 AND field_id = $2)",
            self.quoted
        ))
        .bind(owner)
        .bind(field)
        .fetch_one(conn)
        .await?)
    }

    /// How many records hold each option of the field `field` — a choice or
    /// a multiple choice — by the option's id, in one statement: what
    /// archiving an option takes from, or what an editor of definitions
    /// shows beside it. An option no record holds is not in the map; a field
    /// of another type holds none.
    ///
    /// Each record counts once, however many rows of the option it holds.
    /// It counts the records the connection reads: the application's row
    /// security applies, as it does to [`read`](Self::read).
    ///
    /// ```no_run
    /// # async fn run(conn: &mut sqlx::PgConnection, values: magic_fields::Values, size: uuid::Uuid, large: uuid::Uuid) -> Result<(), magic_fields::Error> {
    /// let counts = values.count_choices(conn, size).await?;
    /// let held_by = counts.get(&large).copied().unwrap_or(0);
    /// # let _ = held_by;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn count_choices(
        &self,
        conn: &mut PgConnection,
        field: Uuid,
    ) -> Result<HashMap<Uuid, u64>, Error> {
        let rows: Vec<(Uuid, i64)> = sqlx::query_as(&format!(
            "SELECT value_option_id, count(DISTINCT owner_id) FROM {} \
             WHERE field_id = $1 AND value_option_id IS NOT NULL \
             GROUP BY value_option_id",
            self.quoted
        ))
        .bind(field)
        .fetch_all(conn)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(option, count)| (option, count.unsigned_abs()))
            .collect())
    }

    /// Writes the values of one record: each field to its value, or to none.
    ///
    /// The fields are read through `definitions`, every value is checked
    /// against its field and the value the record holds
    /// ([`Field::validate`]), and only once all pass is anything written —
    /// in a savepoint, so a refusal of the database (a reference to a row
    /// that is not there) leaves the caller's transaction as it was. The
    /// values are upserted in one statement, a multiple choice a row per
    /// option and several references a row per row referenced, and what
    /// they no longer hold deleted.
    ///
    /// A value that stays in a field of several keeps its row: the rows of
    /// the values gone are deleted, a row whose place moved changes its
    /// `ordinal` alone, and only the new values are inserted; the same
    /// values again write nothing. Values put in another order are written
    /// over, place by place.
    ///
    /// They are written place by place too when another transaction wrote the
    /// field meanwhile, and at an isolation level above `READ COMMITTED`,
    /// PostgreSQL's default. The rows of such fields are locked before
    /// anything is written, in the order of `changes`. A write at a higher
    /// level does not see a value that one at `READ COMMITTED` added since its
    /// own transaction began, and may leave it there.
    ///
    /// Only the fields in `changes` are checked, `required` too: a field
    /// left out keeps what the record holds, or stays without a value. An
    /// application creating a record names every field it requires — with
    /// `None` when it has no value, to be refused. A field whose type was
    /// changed under its values is written over, or cleared.
    ///
    /// ```no_run
    /// # use magic_fields::{Definitions, Value, Values};
    /// # async fn run(pool: sqlx::PgPool, values: Values, definitions: &dyn Definitions, record: uuid::Uuid, plate: uuid::Uuid, notes: uuid::Uuid) -> Result<(), magic_fields::Error> {
    /// let mut tx = pool.begin().await?;
    /// values
    ///     .write(&mut tx, definitions, record, &[
    ///         (plate, Some(Value::Text("ABC-123".into()))),
    ///         (notes, None),
    ///     ])
    ///     .await?;
    /// tx.commit().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn write(
        &self,
        conn: &mut PgConnection,
        definitions: &dyn Definitions,
        owner: Uuid,
        changes: &[(Uuid, Option<Value>)],
    ) -> Result<(), Error> {
        let mut ids: Vec<Uuid> = Vec::with_capacity(changes.len());
        for (id, _) in changes {
            if ids.contains(id) {
                return Err(Error::Repeated(*id));
            }
            ids.push(*id);
        }
        let fields = definitions.fields(conn, &ids).await?;
        let by_id: HashMap<Uuid, &Field> = fields.iter().map(|f| (f.id(), f)).collect();
        let changed: Vec<(&Field, Option<&Value>)> = changes
            .iter()
            .map(|(id, value)| {
                by_id
                    .get(id)
                    .map(|field| (*field, value.as_ref()))
                    .ok_or(Error::UnknownField(*id))
            })
            .collect::<Result<_, _>>()?;

        // Only a choice's held options change what is accepted (an
        // archived option is kept where it was chosen); a row in another
        // column than its field's type is no option held.
        let choices: Vec<Field> = fields
            .iter()
            .filter(|f| matches!(f.rules(), Rules::Choice { .. } | Rules::MultiChoice { .. }))
            .cloned()
            .collect();
        let held = if choices.is_empty() {
            Record::new()
        } else {
            self.rows(conn, &choices, &[owner], true)
                .await?
                .remove(&owner)
                .unwrap_or_default()
        };
        let refused: Vec<Refused> = changed
            .iter()
            .filter_map(|(field, value)| field.validate(*value, held.get(&field.id())).err())
            .collect();
        if !refused.is_empty() {
            return Err(Error::Refused(refused));
        }

        let cells: Vec<(&Field, Vec<Cell>)> = changed
            .into_iter()
            .map(|(field, value)| Ok((field, self.cells(field, value)?)))
            .collect::<Result<_, Error>>()?;
        let mut tx = conn.begin().await?;
        match self.put(&mut tx, owner, &cells).await {
            Err(Error::Database(e)) if self.locatable(&e) => {
                tx.rollback().await?;
                Err(self
                    .locate(conn, owner, &cells)
                    .await?
                    .unwrap_or(Error::Database(e)))
            }
            Err(e) => Err(e),
            Ok(()) => Ok(tx.commit().await?),
        }
    }

    /// Writes `cells`: a field of several values by what changed ([`Edit`]),
    /// any other by place, its rows upserted and those past its last deleted.
    ///
    /// The order is what keeps a place free for who takes it: the values
    /// gone, the rows that move, the values that are new. The rows past the
    /// last are deleted after the upsert, which waits for another writer of
    /// the field, so that the rows of that writer are seen.
    async fn put(
        &self,
        conn: &mut PgConnection,
        owner: Uuid,
        cells: &[(&Field, Vec<Cell>)],
    ) -> Result<(), Error> {
        let held = self.lock(conn, owner, cells).await?;
        let rows = cells.iter().map(|(_, c)| c.len()).sum::<usize>();
        let mut columns = Columns::new(rows, self.references.len());
        let (mut gone, mut moved, mut past) = (Vec::new(), Vec::new(), Vec::new());
        for (field, cells) in cells {
            let id = field.id();
            match held.get(&id).and_then(|held| Edit::of(held, cells)) {
                Some(edit) => {
                    gone.extend(edit.gone.into_iter().map(|at| (id, at)));
                    moved.extend(edit.moved.into_iter().map(|(from, to)| (id, from, to)));
                    for at in edit.new {
                        columns.push(id, at, &cells[at as usize]);
                    }
                }
                None => {
                    for (at, cell) in cells.iter().enumerate() {
                        columns.push(id, at as i16, cell);
                    }
                    past.push((id, cells.len() as i16));
                }
            }
        }

        // The upsert says when the record is not there; when every value
        // stays or goes there is none, and it is asked for.
        if rows > 0 && columns.fields.is_empty() {
            let there: bool = sqlx::query_scalar(&format!(
                "SELECT EXISTS (SELECT 1 FROM {} WHERE {} = $1)",
                self.owner, self.key
            ))
            .bind(owner)
            .fetch_one(&mut *conn)
            .await?;
            if !there {
                return Err(Error::OwnerNotFound(owner));
            }
        }

        self.delete(conn, owner, "=", gone).await?;
        let sql = format!(
            "UPDATE {} SET ordinal = $4 WHERE owner_id = $1 AND field_id = $2 AND ordinal = $3",
            self.quoted
        );
        for (field, from, to) in moved {
            sqlx::query(&sql)
                .bind(owner)
                .bind(field)
                .bind(from)
                .bind(to)
                .execute(&mut *conn)
                .await?;
        }
        if !columns.fields.is_empty() {
            let sql = self.upsert();
            let mut insert = sqlx::query(&sql)
                .bind(owner)
                .bind(columns.fields)
                .bind(columns.ordinals)
                .bind(columns.texts)
                .bind(columns.nums)
                .bind(columns.dates)
                .bind(columns.moments)
                .bind(columns.booleans)
                .bind(columns.options);
            for refs in columns.references {
                insert = insert.bind(refs);
            }
            if insert.execute(&mut *conn).await?.rows_affected() == 0 {
                return Err(Error::OwnerNotFound(owner));
            }
        }
        self.delete(conn, owner, ">=", past).await
    }

    /// Deletes the row of each field at the ordinal beside it (`=`), or its
    /// rows from that ordinal on (`>=`).
    async fn delete(
        &self,
        conn: &mut PgConnection,
        owner: Uuid,
        compared: &str,
        rows: Vec<(Uuid, i16)>,
    ) -> Result<(), Error> {
        if rows.is_empty() {
            return Ok(());
        }
        let (fields, ordinals): (Vec<Uuid>, Vec<i16>) = rows.into_iter().unzip();
        sqlx::query(&format!(
            "DELETE FROM {} v USING unnest($2::uuid[], $3::int2[]) AS k(field_id, ordinal) \
             WHERE v.owner_id = $1 AND v.field_id = k.field_id AND v.ordinal {compared} k.ordinal",
            self.quoted
        ))
        .bind(owner)
        .bind(fields)
        .bind(ordinals)
        .execute(conn)
        .await?;
        Ok(())
    }

    /// The rows the fields of several values among `cells` hold, in their
    /// order, locked until the transaction ends. A field whose rows cannot all
    /// be known is left out, and then written by place.
    ///
    /// A read that waits for another writer answers with the rows there were
    /// when it started: one that writer added is not among them. The count, a
    /// statement later, tells. Above `READ COMMITTED` no statement could, so
    /// nothing is read there: writing every place over is what makes
    /// PostgreSQL refuse the second of two such writes.
    ///
    /// The fields are locked in the order of the changes, so that one order
    /// kept by the application is kept here.
    async fn lock(
        &self,
        conn: &mut PgConnection,
        owner: Uuid,
        cells: &[(&Field, Vec<Cell>)],
    ) -> Result<Held, Error> {
        let several: HashMap<Uuid, &Field> = cells
            .iter()
            .map(|(field, _)| (field.id(), *field))
            .filter(|(_, field)| {
                matches!(
                    field.rules(),
                    Rules::MultiChoice { .. } | Rules::MultiReference { .. }
                )
            })
            .collect();
        let mut held = Held::new();
        if several.is_empty() {
            return Ok(held);
        }
        let ids: Vec<Uuid> = cells
            .iter()
            .map(|(field, _)| field.id())
            .filter(|id| several.contains_key(id))
            .collect();
        let theirs = format!(
            "FROM {} WHERE owner_id = $1 AND field_id = ANY($2)",
            self.quoted
        );
        let rows = sqlx::query(&format!(
            "SELECT field_id, ordinal, {} {theirs} \
                AND current_setting('transaction_isolation') = 'read committed' \
              ORDER BY array_position($2, field_id), ordinal FOR UPDATE",
            self.value_columns(),
        ))
        .bind(owner)
        .bind(&ids)
        .fetch_all(&mut *conn)
        .await?;
        if rows.is_empty() {
            return Ok(held);
        }
        for row in rows {
            let field = several[&row.try_get::<Uuid, _>(0)?];
            let cell = match self.decode(&row, field) {
                Ok(value) => self.cells(field, Some(&value))?.pop(),
                Err(Error::Stored { .. } | Error::UnknownKind { .. }) => None,
                Err(e) => return Err(e),
            };
            let ordinal: i16 = row.try_get(1)?;
            held.entry(field.id()).or_default().push((ordinal, cell));
        }
        let counts: HashMap<Uuid, i64> = sqlx::query_as(&format!(
            "SELECT field_id, count(*) {theirs} GROUP BY field_id"
        ))
        .bind(owner)
        .bind(&ids)
        .fetch_all(conn)
        .await?
        .into_iter()
        .collect();
        held.retain(|field, rows| counts.get(field) == Some(&(rows.len() as i64)));
        // A row that moved while the read waited comes where it was.
        for rows in held.values_mut() {
            rows.sort_by_key(|(ordinal, _)| *ordinal);
        }
        Ok(held)
    }

    /// Every field whose value a foreign key refused, found by writing the
    /// fields one by one, each in a savepoint of its own, all rolled back.
    async fn locate(
        &self,
        conn: &mut PgConnection,
        owner: Uuid,
        cells: &[(&Field, Vec<Cell>)],
    ) -> Result<Option<Error>, Error> {
        let mut tx = conn.begin().await?;
        let mut refused = Vec::new();
        for (field, cells) in cells {
            let mut one = tx.begin().await?;
            match self.put(&mut one, owner, &[(*field, cells.clone())]).await {
                Err(Error::Database(e)) if self.locatable(&e) => {
                    one.rollback().await?;
                    match self.refusal_of(e, field) {
                        Error::Refused(r) => refused.extend(r),
                        other => return Err(other),
                    }
                }
                Err(e) => return Err(e),
                Ok(()) => one.commit().await?,
            }
        }
        tx.rollback().await?;
        Ok((!refused.is_empty()).then_some(Error::Refused(refused)))
    }

    fn cells(&self, field: &Field, value: Option<&Value>) -> Result<Vec<Cell>, Error> {
        Ok(match value {
            None => Vec::new(),
            Some(Value::MultiChoice(ids)) => ids.iter().map(|id| Cell::Option(*id)).collect(),
            Some(Value::MultiReference(references)) => references
                .iter()
                .map(|r| Ok(Cell::Ref(self.kind_at(field, r.kind())?, r.id())))
                .collect::<Result<_, Error>>()?,
            Some(value) => vec![self.cell(field, value)?],
        })
    }

    fn upsert(&self) -> String {
        let lead: String = self.leading.iter().map(|c| format!("{c}, ")).collect();
        let from_owner: String = self.leading.iter().map(|c| format!("o.{c}, ")).collect();
        let every = self.value_names();
        let arrays: String = self
            .references
            .iter()
            .enumerate()
            .map(|(i, _)| format!(", ${}::uuid[]", i + 10))
            .collect();
        let set: Vec<String> = every
            .iter()
            .map(|c| format!("{c} = EXCLUDED.{c}"))
            .collect();
        format!(
            "INSERT INTO {table} ({lead}owner_id, field_id, ordinal, {columns}) \
             SELECT {from_owner}o.{key}, c.field_id, c.ordinal, {from_cells} \
               FROM {owner} o, unnest($2::uuid[], $3::int2[], $4::text[], $5::numeric[], \
                    $6::date[], $7::timestamptz[], $8::boolean[], $9::uuid[]{arrays}) \
                    AS c(field_id, ordinal, {columns}) \
              WHERE o.{key} = $1 \
             ON CONFLICT (owner_id, field_id, ordinal) DO UPDATE SET {set}",
            table = self.quoted,
            owner = self.owner,
            key = self.key,
            columns = every.join(", "),
            from_cells = every
                .iter()
                .map(|c| format!("c.{c}"))
                .collect::<Vec<_>>()
                .join(", "),
            set = set.join(", "),
        )
    }

    fn cell(&self, field: &Field, value: &Value) -> Result<Cell, Error> {
        Ok(match value {
            Value::Text(t) | Value::Email(t) | Value::Phone(t) => Cell::Text(t.clone()),
            Value::Integer(n) => Cell::Num(Decimal::from(*n)),
            Value::Decimal(n) => Cell::Num(*n),
            Value::Boolean(b) => Cell::Bool(*b),
            Value::Date(d) => Cell::Date(*d),
            Value::DateTime(t) => Cell::Ts(*t),
            Value::Choice(id) => Cell::Option(*id),
            Value::Reference(r) => Cell::Ref(self.kind_at(field, r.kind())?, r.id()),
            Value::MultiChoice(_) | Value::MultiReference(_) => {
                unreachable!("a multiple choice or reference is a cell per option or row")
            }
        })
    }

    pub(crate) fn reference_column(&self, field: &Field, kind: &str) -> Result<String, Error> {
        self.kind_at(field, kind)
            .map(|_| format!("value_{kind}_id"))
    }

    fn kind_at(&self, field: &Field, kind: &str) -> Result<usize, Error> {
        self.references
            .iter()
            .position(|k| k == kind)
            .ok_or_else(|| Error::UnknownKind {
                field: field.key().to_owned(),
                kind: kind.to_owned(),
            })
    }

    pub(crate) fn quoted(&self) -> &str {
        &self.quoted
    }

    fn value_names(&self) -> Vec<String> {
        let mut names: Vec<String> = [
            "value_text",
            "value_num",
            "value_date",
            "value_ts",
            "value_bool",
            "value_option_id",
        ]
        .map(String::from)
        .to_vec();
        names.extend(self.references.iter().map(|k| format!("value_{k}_id")));
        names
    }

    fn value_columns(&self) -> String {
        self.value_names().join(", ")
    }

    fn decode(&self, row: &PgRow, field: &Field) -> Result<Value, Error> {
        let stored = || Error::Stored {
            field: field.key().to_owned(),
            expected: field.field_type(),
        };
        let text = || row.try_get::<Option<String>, _>(2);
        let num = || row.try_get::<Option<Decimal>, _>(3);
        let value = match field.rules() {
            Rules::Text { .. } => text()?.map(Value::Text),
            Rules::Email => text()?.map(Value::Email),
            Rules::Phone => text()?.map(Value::Phone),
            Rules::Integer { .. } => num()?
                .filter(|n| n.fract().is_zero())
                .and_then(|n| i64::try_from(n).ok())
                .map(Value::Integer),
            Rules::Decimal { .. } => num()?.map(Value::Decimal),
            Rules::Date { .. } => row.try_get::<Option<Date>, _>(4)?.map(Value::Date),
            Rules::DateTime { .. } => row
                .try_get::<Option<OffsetDateTime>, _>(5)?
                .map(Value::DateTime),
            Rules::Boolean => row.try_get::<Option<bool>, _>(6)?.map(Value::Boolean),
            Rules::Choice { .. } => row.try_get::<Option<Uuid>, _>(7)?.map(Value::Choice),
            Rules::MultiChoice { .. } => row
                .try_get::<Option<Uuid>, _>(7)?
                .map(|id| Value::MultiChoice(vec![id])),
            Rules::Reference { kind } => {
                let at = self.kind_at(field, kind)?;
                row.try_get::<Option<Uuid>, _>(8 + at)?
                    .map(|id| Value::Reference(crate::Reference::new(kind.clone(), id)))
            }
            Rules::MultiReference { kind, .. } => {
                let at = self.kind_at(field, kind)?;
                row.try_get::<Option<Uuid>, _>(8 + at)?
                    .map(|id| Value::MultiReference(vec![crate::Reference::new(kind.clone(), id)]))
            }
        };
        value.ok_or_else(stored)
    }
}

#[derive(Clone, PartialEq)]
enum Cell {
    Text(String),
    Num(Decimal),
    Date(Date),
    Ts(OffsetDateTime),
    Bool(bool),
    Option(Uuid),
    /// The position of its kind among the table's, and the row's key.
    Ref(usize, Uuid),
}

/// The rows of each field of several values, in their order: the ordinal,
/// and the value, `None` when it is of another type than the field's.
type Held = HashMap<Uuid, Vec<(i16, Option<Cell>)>>;

/// What takes the rows a field of several values holds to its new ones,
/// each value that stays in the row it has.
struct Edit {
    /// The ordinals of the values gone.
    gone: Vec<i16>,
    /// The ordinal each row that moves leaves and the one it takes, in the
    /// order they are written: a statement each, for PostgreSQL checks the
    /// primary key row by row, in an order no single `UPDATE` can say.
    /// Going down from the first and then up from the last, a row takes a
    /// place no other holds: the rows that stay keep their order, so the
    /// only one that could hold it has moved before.
    moved: Vec<(i16, i16)>,
    /// The ordinals of the values that are new.
    new: Vec<i16>,
}

impl Edit {
    /// `None` when the values that stay change their order, or a row holds
    /// another type than its field's: the field is then written by place.
    fn of(held: &[(i16, Option<Cell>)], cells: &[Cell]) -> Option<Self> {
        let (mut gone, mut kept) = (Vec::new(), Vec::new());
        for (from, cell) in held {
            let cell = cell.as_ref()?;
            match cells.iter().position(|c| c == cell) {
                Some(to) => kept.push((*from, to as i16)),
                None => gone.push(*from),
            }
        }
        if !kept.windows(2).all(|two| two[0].1 < two[1].1) {
            return None;
        }
        let new = (0..cells.len() as i16)
            .filter(|at| !kept.iter().any(|(_, to)| to == at))
            .collect();
        let down = kept.iter().filter(|(from, to)| to < from);
        let up = kept.iter().rev().filter(|(from, to)| to > from);
        Some(Self {
            gone,
            moved: down.chain(up).copied().collect(),
            new,
        })
    }
}

/// The rows of a write, a column each, as `unnest` takes them.
struct Columns {
    fields: Vec<Uuid>,
    ordinals: Vec<i16>,
    texts: Vec<Option<String>>,
    nums: Vec<Option<Decimal>>,
    dates: Vec<Option<Date>>,
    moments: Vec<Option<OffsetDateTime>>,
    booleans: Vec<Option<bool>>,
    options: Vec<Option<Uuid>>,
    references: Vec<Vec<Option<Uuid>>>,
}

impl Columns {
    fn new(rows: usize, kinds: usize) -> Self {
        Self {
            fields: Vec::with_capacity(rows),
            ordinals: Vec::with_capacity(rows),
            texts: Vec::with_capacity(rows),
            nums: Vec::with_capacity(rows),
            dates: Vec::with_capacity(rows),
            moments: Vec::with_capacity(rows),
            booleans: Vec::with_capacity(rows),
            options: Vec::with_capacity(rows),
            references: vec![Vec::with_capacity(rows); kinds],
        }
    }

    fn push(&mut self, field: Uuid, ordinal: i16, cell: &Cell) {
        self.fields.push(field);
        self.ordinals.push(ordinal);
        self.texts.push(match cell {
            Cell::Text(t) => Some(t.clone()),
            _ => None,
        });
        self.nums.push(match cell {
            Cell::Num(n) => Some(*n),
            _ => None,
        });
        self.dates.push(match cell {
            Cell::Date(d) => Some(*d),
            _ => None,
        });
        self.moments.push(match cell {
            Cell::Ts(t) => Some(*t),
            _ => None,
        });
        self.booleans.push(match cell {
            Cell::Bool(b) => Some(*b),
            _ => None,
        });
        self.options.push(match cell {
            Cell::Option(id) => Some(*id),
            _ => None,
        });
        for (at, column) in self.references.iter_mut().enumerate() {
            column.push(match cell {
                Cell::Ref(kind, id) if *kind == at => Some(*id),
                _ => None,
            });
        }
    }
}

impl Values {
    /// The constraint of this table a foreign key's refusal names, if it
    /// is one a write can break: the field's, an option's, a reference's.
    fn constraint<'e>(&self, e: &'e sqlx::Error) -> Option<&'e str> {
        match e {
            sqlx::Error::Database(db) if db.code().as_deref() == Some("23503") => db.constraint(),
            _ => None,
        }
    }

    fn locatable(&self, e: &sqlx::Error) -> bool {
        self.constraint(e).is_some_and(|c| {
            c == format!("{}_field_fkey", self.name)
                || c == format!("{}_option_fkey", self.name)
                || self
                    .references
                    .iter()
                    .any(|k| c == format!("{}_ref_{k}_fkey", self.name))
        })
    }

    /// A foreign key's refusal of a value (an option or a referenced row
    /// that is not there) is the field's refusal; any other error is the
    /// database's.
    fn refusal_of(&self, e: sqlx::Error, field: &Field) -> Error {
        match self.constraint(&e) {
            Some(c) if c == format!("{}_field_fkey", self.name) => Error::UnknownField(field.id()),
            _ if self.locatable(&e) => Error::Refused(vec![field.refuse(Rule::ReferenceNotFound)]),
            _ => Error::Database(e),
        }
    }
}

pub(crate) fn ident(what: &str, name: &str) -> String {
    let valid = name.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    assert!(valid, "magic_fields: `{name}` is no {what}");
    format!("\"{name}\"")
}

fn qualified(name: &str) -> String {
    let parts: Vec<String> = name.split('.').map(|p| ident("table", p)).collect();
    assert!(parts.len() <= 2, "magic_fields: `{name}` is no table");
    parts.join(".")
}

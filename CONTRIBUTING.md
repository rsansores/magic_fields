# Contributing

Issues and pull requests are welcome.

## The tests

The suite needs a PostgreSQL (14 or later) whose user is a superuser: each
test of `tests/` gets a database of its own from `#[sqlx::test]`, installs
the crate's SQL into it and loads one of two hosts. `tests/fixtures/flat.sql`
is shaped like an application with a tenant on every row: unversioned
definitions with their rules in columns, options with an archive, and, on
the table of values the crate created, a column, an audit trigger and
row-level security of its own; its tests read and write as the role
`magic_fields_host`, which the first test to run creates (`NOLOGIN`, neither
superuser nor owner) and every later run reuses.
`tests/fixtures/versioned.sql` is shaped like versioned forms: a field's
identity is stable and each version says whether it is required and its
bounds; it has no leading column.

```sh
export DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres
cargo test --all-features
cargo run --example trucks
```

`tests/it/schema.rs` reads what `magic_fields_create_values` creates from the
catalogue; `tests/it/values.rs` reads and writes both hosts' values;
`tests/it/plans.rs` seeds a table and holds the plan of a listing filtered by
a field of each comparable type to the index of that type, and that of a
filtered page sorted by a field to the table's primary key (a sort's `LEFT
JOIN` cannot be driven by a partial index: a record with no value has no row
there). The integration tests are one crate, `tests/it/`.

The unit tests (`src/`) need no database: every type's JSON, every rule of
every type at its boundaries, and, with the `utoipa` feature, the schemas.
Two snapshots are held to what the crate makes: `src/snapshots/values.json`
(a value of every type, which the Vue package's contract reads) and
`src/snapshots/schemas.json` (the OpenAPI schemas);
`UPDATE_SNAPSHOTS=1 cargo test --lib --all-features` writes them anew. Read
the difference before committing it. The README's Rust blocks are doctests
(`ReadmeDoctests` in `src/lib.rs`), so an example that no longer compiles
fails the suite.

## The Vue package's contract

The Vue package (`vue/`) reads what the crate serializes and checks a value
as the crate does. `src/contract_tests.rs` writes both halves of that
contract into `vue/src/core/contract/`: `types.ts`, the package's types,
generated from the crate's with [ts-rs](https://docs.rs/ts-rs) (a test-only
dependency), and the fixtures — a definition and a value of every type, the
crate's limits, and the crate's verdict on every case of a table that
breaks each rule on both sides of each bound (`verdicts.ts`). The package's
type-check holds the fixtures to the types, and its tests run its own
validation over every case and expect the crate's verdict, refusal for
refusal. A change on either side fails the other;
`UPDATE_CONTRACT=1 cargo test --lib` writes the contract anew.

```sh
cd vue
pnpm install
pnpm test && pnpm type-check && pnpm lint && pnpm knip
pnpm dev   # the demo, at http://localhost:5199
```

## The public API

What a caller can name is listed in `public-api/all-features.txt`, and CI
fails when the crate's API is not that list. A change to the API is a
change to the list, made on purpose:

```sh
rustup toolchain install nightly-2026-10-10 --profile minimal
cargo install cargo-public-api --version 0.52.0 --locked
cargo +nightly-2026-10-10 public-api --all-features -s > public-api/all-features.txt
```

## The README

`scripts/check-links.sh` checks every link the documents and the rustdoc
comments make into the repository, anchors included, against the tree, with
no network; it needs [lychee](https://lychee.cli.rs).

## What CI checks

`.github/workflows/ci.yml`, on every pull request and every push to main:

- **lint** — `cargo fmt --check`; `cargo clippy -D warnings`; the docs with
  `-D warnings`.
- **dependencies** — `cargo deny check` (advisories, licenses, sources and
  unmaintained crates anywhere in the graph; `deny.toml`); **unused** —
  `cargo machete`. A scheduled workflow (`advisories.yml`) runs the
  advisories check daily, on days nothing is pushed, and Dependabot proposes
  the new versions of the actions and the crates.
- **workflows** — zizmor over `.github/`: every action pinned to a commit,
  no token left behind by a checkout, no expression injected into a script.
- **test** — the suite and the example, against PostgreSQL 14 and 18.
- **no-features** — clippy and the unit tests with no feature on, so that
  what `utoipa` adds is never what the rest needs.
- **public-api** — the API against `public-api/`.
- **msrv** — the crate builds on Rust 1.88.
- **vue** — the package formatted, linted, type-checked (its fixtures
  against the generated types), every export used (`knip`), tested, packed
  and read as npm and TypeScript read it (`publint`, `attw`), and its demo
  built.
- **links** — every link into the repository resolves.
- **package** — `cargo package`, the tarball built as crates.io will.

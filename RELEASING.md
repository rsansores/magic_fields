# Releasing

`magic_fields` and `magic_fields_vue` are released together, at one
version, by one click: **Actions → Release → Run workflow** on `main`, with
the version. `.github/workflows/release.yml` then:

1. sets the version in `Cargo.toml`, the lockfile and `vue/package.json`
   and dates the changelog's unreleased entry (`scripts/set-version.sh`),
   in the working tree only, and packs and verifies the crate at it;
2. runs CI on the commit released — the tree before the version is set; the
   version's own change is verified by step 1's `cargo package`, which
   builds the crate from its tarball — and packs the Vue package at the
   version;
3. waits for a maintainer to approve the `release` environment, then
   publishes the crate, then the Vue package;
4. only once both registries took the release, commits `release: v<version>` on
   the commit released, tags it `v<version>`, pushes the tag, and moves
   `main` to it.

The Vue package has no version of its own: it reads what the crate of the
same version serializes, and checks a value as that version checks it, so
a release of either is a release of both, even when only one of them
changed. A release that only adds is a patch (`0.1.1`); one that changes
what a caller reads — the JSON of a value, a definition or a refusal, a
rule, a column of the table the SQL function creates — is a minor release
of both (`0.2.0`) until 1.0.

*Dry run* does steps 1 and 2 and publishes, commits and tags nothing.

Before the click, the changelog's entry for the release is written: an
`## <version> — unreleased` (or `## Unreleased`) heading the release dates.
It says, for a caller upgrading, what in the API changed (the difference in
`public-api/`), any change in the JSON of a value, a definition or a
refusal (the difference in `src/snapshots/` and `vue/src/core/contract/`),
any change in what the Vue package exports, and any change in what
`magic_fields_create_values` creates — a table created by an older version
is the caller's to bring along, in a migration of its own, and the entry
says how.

A release that fails half-way for a cause outside the code (a token, an
approval, the network) — the crate published, the package refused — is
finished by fixing that cause and running the failed jobs again: a
publication whose version its registry already has says so and succeeds. A failure that needs a change to the code needs a new
version. The release refuses a version that is not semver, one tagged
already, and a run on any branch but `main`. The tag is pushed on its own;
`main` is moved to it after, and refused when something was merged while
the release ran — the release is out all the same (both registries, the
tag), and the tag is merged
into `main` by a pull request.

Nothing that compiles holds a credential. The `prepare` job packs and
verifies the tarball, the version set; the publishing job packs the same
tree again and publishes it without building it (`cargo publish
--no-verify`, in `scripts/publish-crate.sh`), so no build script or proc
macro runs next to a token. The Vue package is packed (`pnpm pack`, which
builds it) by the `vue-pack` job, with no credentials, and the tarball is
what the publishing job publishes, with npm's provenance. Every action is
pinned to a commit (`.github/dependabot.yml` proposes the new ones, and
those of the lockfiles, cargo's and npm's), CI's `workflows` job runs [zizmor](https://docs.zizmor.sh) over
the workflows, and a scheduled workflow (`advisories.yml`) looks every day
for an advisory published against what the lockfile holds.

## Once, before the first release

- In the repository's settings, **Environments → New environment**
  `release`, with the maintainers who approve a release as its required
  reviewers.
- A crate's first version has no one to trust yet — crates.io attaches a
  Trusted Publisher only to a crate that exists — so 0.1.0 is published with
  a token, as the `release` environment's secret `CARGO_REGISTRY_TOKEN`: a
  crates.io token (Account Settings → API Tokens) with the scopes
  `publish-new` and `publish-update`.
- npm, likewise, trusts a publisher only for a package that exists, so
  `magic_fields_vue` 0.1.0 is published with the `release` environment's
  secret `NPM_TOKEN`: an npm granular access token, read and write on
  packages, allowed to publish new ones, of an account that may publish
  `magic_fields_vue`.
- **Pages → Build and deployment → Source: GitHub Actions**, so the `Pages`
  workflow can publish the Vue package's demo at
  <https://rsansores.github.io/magic_fields/>, which its README links to.

A dry run packs both as the release would and publishes nothing: run one
first, and read the `vue-tarball` artifact.

## Once, after the first release

Make the workflow the only publisher, and delete the token: on crates.io,
the crate's **Settings → Trusted Publishing → Add**: owner `rsansores`,
repository `magic_fields`, workflow `release.yml`, environment `release`.
On npm, the package's **Settings → Trusted Publisher → GitHub Actions**:
owner `rsansores`, repository `magic_fields`, workflow `release.yml`,
environment `release` (`npm trust list magic_fields_vue` shows it). Then
delete both secrets from the `release` environment and revoke the tokens.
The workflow still names `CARGO_REGISTRY_TOKEN` and `NPM_TOKEN` as fallbacks, for a crate
whose trust is lost; set it only for as long as it takes to publish, and
revoke it after.

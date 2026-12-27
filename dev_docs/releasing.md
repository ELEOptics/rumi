# Releasing to crates.io

A person does this, from their own crates.io account (ADR-0101). A published version is permanent: it can be yanked, so
that new projects stop picking it, but never deleted or replaced.

## Before

1. In the root `Cargo.toml`, set the new version in `[workspace.package]` and in every `=` version below it. Until 1.0, a
   release that breaks the API raises the middle number, any other the last one.
2. Get that on `main` through a pull request, with the full gate (`scripts/check.sh --full`) green.
3. On that commit of `main`, with nothing uncommitted, build every package from its packed files. Nothing is uploaded:

```bash
cargo publish --workspace --dry-run
```

## Publish

Sign in once with a token from [crates.io/settings/tokens](https://crates.io/settings/tokens) that may publish new crates
and updates:

```bash
cargo login
```

This lists the crates in the order they go up, and which of them crates.io already has at this version:

```bash
scripts/publish.sh
```

This uploads the missing ones:

```bash
scripts/publish.sh --publish
```

crates.io takes 5 new crates at once and then one every 10 minutes, so the first release takes almost three hours. The
script waits when crates.io tells it to. If it stops for another reason, run it again: it goes on where it stopped. Later
releases take minutes.

## After

- Tag the commit `v<version>` and push the tag.
- After the first release only: replace "isn't on crates.io yet" and the git dependency in `docs/getting-started.md`
  (section 8), and the matching lines in `README.md` (Is it complete?) and `docs/status.md` (Stability).

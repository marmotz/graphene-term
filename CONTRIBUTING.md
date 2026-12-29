# Contributing to Graphene Term

Thanks for your interest in Graphene. Bug reports, ideas and pull requests are welcome.

## Reporting a problem

Report a vulnerability privately, as described in the [security policy](SECURITY.md), never
in a public issue.

Open an [issue](https://github.com/marmotz/graphene-term/issues) with:

- your system (distribution or macOS version, Wayland or X11) and Graphene's version
  (`graphene --version`);
- what you did, what you expected, what happened;
- the logs when relevant: run `RUST_LOG=debug graphene` from another terminal.

## Prerequisites

- **Rust** (stable), installed with [rustup](https://rustup.rs). The repository pins
  the stable toolchain in `rust-toolchain.toml`, so rustup picks it automatically.
- **Git** and a **C compiler**: `build-essential` on Debian and Ubuntu, `gcc` on
  Fedora, the Xcode Command Line Tools on macOS (`xcode-select --install`).
- **Perl** and **make**, on Linux: they build the OpenSSL compiled into the binary
  (`perl` on Debian and Ubuntu, `perl-core` and `make` on Fedora).
- **Python 3** to run the scripts' tests and the terminal benchmark (optional).

## Build and run

```bash
git clone https://github.com/marmotz/graphene-term.git
cd graphene-term
cargo run                    # debug build
cargo run --release          # optimized build
```

## The site

The user guide is also published as a site, in `site/`. It needs Node.js 22.23.4 or later,
and Graphene never needs it:

```bash
cd site
npm ci
npm run dev                  # preview the site
npm test && npm run build    # the checks of the CI
```

The pages are written from `docs/<lang>/`: edit them there, never in `site/`. See
[Site](docs/dev/development.md#site).

## Before opening a pull request

Run the same checks as the CI:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

- The lints are declared in `Cargo.toml`: no `unwrap`, `expect` or `println!` outside of the
  tests, and a `// SAFETY:` comment above each `unsafe` block. See
  [Lint policy](docs/dev/decisions.md#lint-policy-in-cargotoml).
- Add or update tests with every change: unit tests in a file next
  to the code (`foo/tests.rs` for `foo.rs`, declared by `#[cfg(test)] mod tests;`,
  never inline), integration tests in `tests/`. See
  [Tests](docs/dev/development.md#tests).
- When you add or change a configuration key, update `config.default.toml` and the
  configuration pages ([en](docs/en/configuration.md), [fr](docs/fr/configuration.md),
  [es](docs/es/configuration.md), [de](docs/de/configuration.md),
  [it](docs/it/configuration.md)).
- When you change a user-visible behaviour, update the
  [user documentation](docs/en/README.md) in English, French, Spanish, German and
  Italian.

## Fuzzing

The parsers of what programs write (kitty graphics, sixel, the private and notification
sequences, the tmux control mode) have a [`cargo fuzz`](https://rust-fuzz.github.io/book/)
target each in `fuzz/`: `images`, `sixel`, `kitty`, `signals` and `tmux`. Fuzzing needs a
nightly toolchain; the application stays on the stable one.

```bash
rustup toolchain install nightly --profile minimal
cargo install cargo-fuzz --version 0.13.2 --locked
mkdir -p fuzz/corpus/sixel
cargo +nightly fuzz run sixel fuzz/corpus/sixel fuzz/seeds/sixel -- -max_total_time=600 -max_len=65536
```

The first directory receives the inputs the fuzzer finds, and is not tracked by git. A
target that fails writes its input under `fuzz/artifacts/<target>/`; run it again with
`cargo +nightly fuzz run <target> <file>`.

A seed is a small file of `fuzz/seeds/<target>/`, one valid input or one input that once
failed. `cargo test` replays them all, so add the input of a failure there with its fix.
The first byte of an `images`, `signals` or `tmux` input says where the rest is cut into
two reads, and the payloads of a `kitty` input are separated by `ESC`.

CI also runs every target weekly, and emails a failure to the maintainer instead of
showing it (see [Weekly fuzzing](docs/dev/architecture.md#weekly-fuzzing)).

A failure may be a vulnerability: report it as described in the
[security policy](SECURITY.md), never in a public issue or pull request before the fix is
released.

## Translations

The texts of the interface are in the Fluent files of [`i18n/`](i18n/). To review a
language, fix a translation or mark a language as reviewed, see
[Translating Graphene](i18n/CONTRIBUTING.md).

## Branches and pull requests

- `develop` is the default branch: create your branch from `develop` and open your
  pull request against `develop`. `main` only receives releases.
- Write commit messages in the [Conventional Commits](https://www.conventionalcommits.org)
  format: `feat: ...`, `fix: ...`, `docs: ...`, `refactor: ...`, `test: ...`.
- Add a changeset to every pull request: run `node scripts/changeset.mjs add`, or write
  the TOML file by hand (see [Changesets](.changeset/README.md)). It describes the change
  for the users, in English, French, Spanish, German and Italian (the last three can be
  machine translated and are reviewed by the maintainers), and becomes a line of the
  release notes and of the "What's new" of the application. When the change has no effect
  for them (internal documentation, CI, refactoring), add an empty one with
  `--type none`. CI fails without a changeset.
- Keep a pull request to one subject, and describe what it changes and how you tested
  it.

## Contributor documentation

- [Development guide](docs/dev/development.md): toolchain, commands, tests,
  benchmarks, releases.
- [Architecture](docs/dev/architecture.md): modules, threads, data flow, rendering.
- [Technical decisions](docs/dev/decisions.md): the choices made and why.
- [Vision and roadmap](docs/dev/vision.md).

## License

By contributing, you agree that your contributions are licensed under the same terms as
the project: [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

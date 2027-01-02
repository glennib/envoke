# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.4.2](https://github.com/glennib/envoke/compare/v2.4.1...v2.4.2) - 2027-01-02

### Other

- *(deps)* update rust crate thiserror to v2.0.32 ([#189](https://github.com/glennib/envoke/pull/189))
- *(deps)* update rust crate thiserror to v2.0.31 ([#188](https://github.com/glennib/envoke/pull/188))
- *(deps)* update rust crate thiserror to v2.0.30 ([#187](https://github.com/glennib/envoke/pull/187))
- *(deps)* update rust crate thiserror to v2.0.28 ([#186](https://github.com/glennib/envoke/pull/186))
- *(deps)* update rust crate serde_json to v1.0.158 ([#185](https://github.com/glennib/envoke/pull/185))
- *(deps)* update dependency cargo:cargo-nextest to v0.9.155 ([#184](https://github.com/glennib/envoke/pull/184))
- *(deps)* update rust crate thiserror to v2.0.27 ([#183](https://github.com/glennib/envoke/pull/183))
- *(deps)* lock file maintenance ([#182](https://github.com/glennib/envoke/pull/182))
- *(deps)* update rust crate thiserror to v2.0.26 ([#181](https://github.com/glennib/envoke/pull/181))
- *(deps)* update dependency cargo:release-plz to v0.5.1 ([#180](https://github.com/glennib/envoke/pull/180))
- *(deps)* update rust crate serde-saphyr to v3.2.0 ([#179](https://github.com/glennib/envoke/pull/179))
- *(deps)* update rust to v1.101.0 ([#178](https://github.com/glennib/envoke/pull/178))
- *(deps)* update rust crate thiserror to v2.0.24 ([#177](https://github.com/glennib/envoke/pull/177))
- *(deps)* update rust crate thiserror to v2.0.23 ([#176](https://github.com/glennib/envoke/pull/176))
- *(deps)* lock file maintenance ([#174](https://github.com/glennib/envoke/pull/174))
- *(deps)* update dependency cargo-binstall to v1.31.0 ([#173](https://github.com/glennib/envoke/pull/173))

## [2.4.1](https://github.com/glennib/envoke/compare/v2.4.0...v2.4.1) - 2026-12-20

### Fixed

- reject duplicate keys in envoke.yaml
- reject unknown keys in envoke.yaml

## [2.4.0](https://github.com/glennib/envoke/compare/v2.3.0...v2.4.0) - 2026-12-20

### Added

- let cmd and sh sources read other variables via `vars`
- expose environment, tags and overrides to cmd and sh sources

### Fixed

- create --output files with owner-only permissions
- replace deprecated serde_yml with serde-saphyr

### Other

- resolve variables one dependency level at a time
- share subprocess handling between cmd and sh sources
- fix README examples that no longer match the config format

## [2.3.0](https://github.com/glennib/envoke/compare/v2.2.0...v2.3.0) - 2026-12-15

### Added

- print warnings by default
- add global --log flag (env ENVOKE_LOG) for the tracing filter

## [2.2.0](https://github.com/glennib/envoke/compare/v2.1.7...v2.2.0) - 2026-12-15

### Added

- *(exec)* add --unset-omitted to strip skipped variables from the child

### Other

- fmt nightly

## [2.1.7](https://github.com/glennib/envoke/compare/v2.1.6...v2.1.7) - 2026-12-15

### Other

- *(deps)* update dependency cargo-binstall to v1.30.0 ([#165](https://github.com/glennib/envoke/pull/165))
- *(deps)* update tokio-tracing monorepo ([#168](https://github.com/glennib/envoke/pull/168))
- *(deps)* update dependency cargo:cargo-nextest to v0.9.154 ([#167](https://github.com/glennib/envoke/pull/167))
- *(deps)* lock file maintenance ([#166](https://github.com/glennib/envoke/pull/166))
- *(deps)* update rust crate chrono to v0.4.46 ([#164](https://github.com/glennib/envoke/pull/164))
- *(deps)* update rust crate serde to v1.0.230 ([#163](https://github.com/glennib/envoke/pull/163))
- *(deps)* update rust crate serde_json to v1.0.157 ([#162](https://github.com/glennib/envoke/pull/162))
- *(deps)* lock file maintenance ([#161](https://github.com/glennib/envoke/pull/161))
- *(deps)* update rust crate serde_json to v1.0.156 ([#160](https://github.com/glennib/envoke/pull/160))
- *(deps)* update dependency cargo:release-plz to v0.5.0 ([#159](https://github.com/glennib/envoke/pull/159))
- *(deps)* lock file maintenance ([#158](https://github.com/glennib/envoke/pull/158))
- *(deps)* update dependency cargo-binstall to v1.29.0 ([#157](https://github.com/glennib/envoke/pull/157))
- *(deps)* update rust to v1.100.1 ([#156](https://github.com/glennib/envoke/pull/156))

## [2.1.6](https://github.com/glennib/envoke/compare/v2.1.5...v2.1.6) - 2026-11-21

### Other

- *(deps)* update dependency cargo-binstall to v1.28.0 ([#152](https://github.com/glennib/envoke/pull/152))
- *(deps)* update rust crate clap to v4.6.9 ([#151](https://github.com/glennib/envoke/pull/151))
- *(deps)* update rust crate clap to v4.6.8 ([#149](https://github.com/glennib/envoke/pull/149))
- *(deps)* update rust crate clap_complete to v4.6.12 ([#150](https://github.com/glennib/envoke/pull/150))
- *(deps)* lock file maintenance ([#148](https://github.com/glennib/envoke/pull/148))
- *(deps)* update dependency cargo:cargo-nextest to v0.9.152 ([#147](https://github.com/glennib/envoke/pull/147))
- *(deps)* update rust to v1.100.0 ([#146](https://github.com/glennib/envoke/pull/146))
- *(deps)* update dependency cargo-binstall to v1.27.0 ([#145](https://github.com/glennib/envoke/pull/145))

## [2.1.5](https://github.com/glennib/envoke/compare/v2.1.4...v2.1.5) - 2026-11-08

### Other

- upgrade dist to 0.34.0

## [2.1.4](https://github.com/glennib/envoke/compare/v2.1.3...v2.1.4) - 2026-11-07

### Fixed

- *(deps)* migrate to the minijinja 3 serde API
- *(deps)* update rust crate minijinja to v3

### Other

- snapshot the exact `-f json` output
- note that json whitespace and list repr follow minijinja
- pin tojson round-trips across the JSON-family presets
- *(deps)* update dependency cargo:release-plz to v0.3.170 ([#135](https://github.com/glennib/envoke/pull/135))
- *(deps)* update dependency cargo:cargo-nextest to v0.9.148 ([#136](https://github.com/glennib/envoke/pull/136))
- *(deps)* update dependency cargo:cargo-dist to v0.34.0 ([#140](https://github.com/glennib/envoke/pull/140))
- *(deps)* update dependency cargo-binstall to v1.25.0 ([#132](https://github.com/glennib/envoke/pull/132))
- *(deps)* lock file maintenance ([#134](https://github.com/glennib/envoke/pull/134))
- *(deps)* update rust crate serde_json to v1.0.152 ([#138](https://github.com/glennib/envoke/pull/138))
- pin the Rust toolchain in rust-toolchain.toml
- use assert_eq! for empty-collection assertions
- *(deps)* lock file maintenance ([#131](https://github.com/glennib/envoke/pull/131))
- *(deps)* update dependency cargo-binstall to v1.24.0 ([#130](https://github.com/glennib/envoke/pull/130))
- *(deps)* update rust crate thiserror to v2.0.21 ([#129](https://github.com/glennib/envoke/pull/129))
- *(deps)* update dependency cargo:cargo-nextest to v0.9.146 ([#128](https://github.com/glennib/envoke/pull/128))
- *(deps)* lock file maintenance ([#127](https://github.com/glennib/envoke/pull/127))
- *(deps)* update dependency cargo:release-plz to v0.3.169 ([#126](https://github.com/glennib/envoke/pull/126))
- *(deps)* update dependency cargo:release-plz to v0.3.168 ([#125](https://github.com/glennib/envoke/pull/125))
- *(deps)* update dependency cargo:cargo-nextest to v0.9.145 ([#124](https://github.com/glennib/envoke/pull/124))
- *(deps)* update rust crate clap_complete to v4.6.11 ([#123](https://github.com/glennib/envoke/pull/123))
- *(deps)* update rust crate clap to v4.6.7 ([#121](https://github.com/glennib/envoke/pull/121))
- *(deps)* update rust crate clap_complete to v4.6.10 ([#122](https://github.com/glennib/envoke/pull/122))
- *(deps)* lock file maintenance ([#120](https://github.com/glennib/envoke/pull/120))
- *(deps)* update rust crate textwrap to v0.16.4 ([#119](https://github.com/glennib/envoke/pull/119))
- *(deps)* update dependency cargo:release-plz to v0.3.167 ([#118](https://github.com/glennib/envoke/pull/118))
- *(deps)* update dependency cargo:cargo-nextest to v0.9.144 ([#116](https://github.com/glennib/envoke/pull/116))
- *(deps)* update dependency cargo:release-plz to v0.3.165 ([#117](https://github.com/glennib/envoke/pull/117))
- *(deps)* update rust crate textwrap to v0.16.3 ([#115](https://github.com/glennib/envoke/pull/115))
- *(deps)* update dependency cargo:release-plz to v0.3.164 ([#114](https://github.com/glennib/envoke/pull/114))
- *(deps)* update dependency cargo:release-plz to v0.3.163 ([#113](https://github.com/glennib/envoke/pull/113))
- *(deps)* lock file maintenance ([#112](https://github.com/glennib/envoke/pull/112))
- *(deps)* update dependency cargo-binstall to v1.23.0 ([#111](https://github.com/glennib/envoke/pull/111))
- *(deps)* update dependency cargo:release-plz to v0.3.162 ([#110](https://github.com/glennib/envoke/pull/110))
- *(deps)* update dependency cargo:release-plz to v0.3.161 ([#108](https://github.com/glennib/envoke/pull/108))

## [2.1.3](https://github.com/glennib/envoke/compare/v2.1.2...v2.1.3) - 2026-08-31

### Other

- *(deps)* lock file maintenance ([#107](https://github.com/glennib/envoke/pull/107))
- *(deps)* lock file maintenance ([#106](https://github.com/glennib/envoke/pull/106))
- *(deps)* update dependency cargo-binstall to v1.22.0 ([#105](https://github.com/glennib/envoke/pull/105))

## [2.1.2](https://github.com/glennib/envoke/compare/v2.1.1...v2.1.2) - 2026-08-08

### Other

- *(deps)* update rust crate minijinja to v2.23.0 ([#99](https://github.com/glennib/envoke/pull/99))
- *(deps)* update rust crate clap_complete to v4.6.9 ([#98](https://github.com/glennib/envoke/pull/98))
- *(deps)* update rust crate thiserror to v2.0.20 ([#100](https://github.com/glennib/envoke/pull/100))
- *(deps)* update rust crate clap to v4.6.6 ([#97](https://github.com/glennib/envoke/pull/97))
- *(deps)* update dependency cargo:cargo-nextest to v0.9.143 ([#96](https://github.com/glennib/envoke/pull/96))
- *(deps)* update rust crate minijinja to v2.22.0 ([#95](https://github.com/glennib/envoke/pull/95))
- *(deps)* update rust crate clap to v4.6.5 ([#94](https://github.com/glennib/envoke/pull/94))
- *(deps)* update dependency cargo:release-plz to v0.3.160 ([#92](https://github.com/glennib/envoke/pull/92))
- *(deps)* update dependency cargo:cargo-nextest to v0.9.140 ([#91](https://github.com/glennib/envoke/pull/91))

## [2.1.1](https://github.com/glennib/envoke/compare/v2.1.0...v2.1.1) - 2026-07-27

### Other

- *(deps)* update rust crate schemars to v1.2.2 ([#90](https://github.com/glennib/envoke/pull/90))
- *(deps)* update rust crate clap_complete to v4.6.8 ([#89](https://github.com/glennib/envoke/pull/89))
- *(deps)* lock file maintenance ([#88](https://github.com/glennib/envoke/pull/88))
- *(deps)* update dependency cargo-binstall to v1.21.1 ([#87](https://github.com/glennib/envoke/pull/87))

## [2.1.0](https://github.com/glennib/envoke/compare/v2.0.4...v2.1.0) - 2026-07-14

### Added

- make dotenv and shell-export formats wrap comments that come from long descriptions
- add wrap filter

### Other

- *(deps)* update actions/checkout action to v7
- *(deps)* update actions/cache action to v6
- use cargo insta
- add dotenv_escape filter to cli help docs
- fmt
- *(deps)* update dependency cargo-binstall to v1.21.0 ([#79](https://github.com/glennib/envoke/pull/79))

## [2.0.4](https://github.com/glennib/envoke/compare/v2.0.3...v2.0.4) - 2026-06-22

### Other

- *(deps)* lock file maintenance ([#71](https://github.com/glennib/envoke/pull/71))
- *(deps)* update dependency cargo-binstall to v1.20.1 ([#70](https://github.com/glennib/envoke/pull/70))
- *(deps)* update dependency jq to v1.8.2 ([#69](https://github.com/glennib/envoke/pull/69))
- *(deps)* update rust crate minijinja to v2.21.0 ([#67](https://github.com/glennib/envoke/pull/67))
- *(deps)* lock file maintenance ([#66](https://github.com/glennib/envoke/pull/66))
- *(deps)* update dependency cargo-binstall to v1.20.0 ([#65](https://github.com/glennib/envoke/pull/65))

## [2.0.3](https://github.com/glennib/envoke/compare/v2.0.2...v2.0.3) - 2026-06-02

### Fixed

- *(deps)* update rust crate serde_yml to 0.0.13 ([#60](https://github.com/glennib/envoke/pull/60))

### Other

- *(deps)* update rust crate minijinja to v2.20.0 ([#58](https://github.com/glennib/envoke/pull/58))
- *(deps)* update rust crate serde_json to v1.0.150 ([#59](https://github.com/glennib/envoke/pull/59))
- make renovate automerge
- pin mise dependencies

## [2.0.2](https://github.com/glennib/envoke/compare/v2.0.1...v2.0.2) - 2026-04-26

### Fixed

- use visible aliases

### Other

- don't do release builds in ci

## [2.0.1](https://github.com/glennib/envoke/compare/v2.0.0...v2.0.1) - 2026-04-22

### Other

- small fix
- set envoke-env version to 2

## [2.0.0](https://github.com/glennib/envoke/compare/v1.12.0...v2.0.0) - 2026-04-22

### Migration from v1

v2 has four breaking changes. Each section lists the v1 invocation on the left
and its v2 equivalent on the right.

#### CLI split into subcommands

The flat `envoke [FLAGS] [ENV] [-- CMD...]` grammar is gone. Each mode is now
its own subcommand.

| v1 | v2 |
| --- | --- |
| `envoke prod` | `envoke render prod` (alias `envoke r prod`) |
| `envoke prod -- ./serve` | `envoke exec prod -- ./serve` (alias `envoke x prod -- ./serve`) |
| `envoke --schema` | `envoke schema` |
| `envoke --completions bash` | `envoke completions bash` |
| `envoke --list-environments` | `envoke meta environments` |
| `envoke --list-tags` | `envoke meta tags` |
| `envoke --list-overrides` | `envoke meta overrides` |

`-o/--output`, `-f/--format`, and `--template` are now `render`-only and error
under other subcommands. `-c/--config`, `-q/--quiet`, `--no-parallel`,
`-t/--tag`, `--all-tags`, and `-O/--override` remain global and may appear
before or after the subcommand. When repeatable flags (`-t/--tag`,
`-O/--override`) are split across the subcommand boundary, they follow
last-write-wins — pick one side.

#### `--prepend-export` removed

Superseded by `--format shell-export` in v1.12.0 and now retired.

| v1 | v2 |
| --- | --- |
| `envoke prod --prepend-export` | `envoke render prod --format shell-export` |

#### `--format shell` removed; default format is now `dotenv`

| v1 | v2 |
| --- | --- |
| `envoke prod` (default `shell`) | `envoke render prod` (default `dotenv`) |
| `envoke prod --format shell` | `envoke render prod --format shell-export` |

The `dotenv` encoding was reworked for portability: literal strings round-trip
unchanged across `dotenvy` (mise, Rust), `godotenv` (Docker Compose),
`python-dotenv`, and `node dotenv`, and `$` never expands at the consumer.
A new `dotenv_escape` minijinja filter is exposed in both output templates and
variable-source templates.

#### `skip` source is now a bare string

```yaml
# v1
envs:
  prod:
    skip: true

# v2
envs:
  prod: skip
```

`skip: false` was never meaningful (it was rejected at runtime); the object
form is simply gone.

### Fixed

- *(render)* [**breaking**] drop shell format, portable dotenv encoding

### Other

- *(resolve)* bound external source fan-out with a worker pool
- sync internal doc comments and test fixtures with v2 CLI
- *(cli)* [**breaking**] drop --prepend-export
- *(cli)* [**breaking**] split into subcommands (render, exec, meta, schema, completions)
- *(config)* [**breaking**] Source::Skip becomes a unit variant

## [1.12.0](https://github.com/glennib/envoke/compare/v1.11.0...v1.12.0) - 2026-04-21

### Added

- *(cli)* add `--format` with curated output presets

## [1.11.0](https://github.com/glennib/envoke/compare/v1.10.1...v1.11.0) - 2026-04-21

### Added

- *(cli)* add exec form `envoke <env> -- <cmd>`

### Other

- polish README and sync CLAUDE.md for the exec form

## [1.10.1](https://github.com/glennib/envoke/compare/v1.10.0...v1.10.1) - 2026-04-20

### Other

- promote envoke-env mise plugin in README

## [1.10.0](https://github.com/glennib/envoke/compare/v1.9.0...v1.10.0) - 2026-04-20

### Added

- read target environment from `ENVOKE_ENV` env var

## [1.9.0](https://github.com/glennib/envoke/compare/v1.8.1...v1.9.0) - 2026-04-16

### Added

- parallelize cmd/sh source resolution

### Fixed

- disable `format_strings` in rustfmt to prevent mangling help text

## [1.8.1](https://github.com/glennib/envoke/compare/v1.8.0...v1.8.1) - 2026-04-15

### Other

- Merge pull request #41 from glennib/renovate/clap-4.x-lockfile
- Merge pull request #39 from glennib/claude/add-miette-diagnostics-KXtbn

## [1.8.0](https://github.com/glennib/envoke/compare/v1.7.2...v1.8.0) - 2026-04-15

### Added

- enable `tojson` filter in minijinja templates

### Other

- *(deps)* update rust crate clap_complete to v4.6.2
- *(deps)* update rust crate minijinja to v2.19.0
- ignore autogenerated release workflow in Renovate
- *(deps)* update actions/checkout action to v6
- upgrade dist

## [1.7.2](https://github.com/glennib/envoke/compare/v1.7.1...v1.7.2) - 2026-03-07

### Other

- update Cargo.lock dependencies

## [1.7.1](https://github.com/glennib/envoke/compare/v1.7.0...v1.7.1) - 2026-03-02

### Other

- Merge pull request #27 from glennib/renovate/clap-4.x-lockfile
- Merge pull request #28 from glennib/renovate/anyhow-1.x-lockfile
- Merge pull request #29 from glennib/renovate/minijinja-2.x-lockfile
- *(deps)* update rust crate chrono to v0.4.44
- *(deps)* update actions/cache action to v5
- Add renovate.json

## [1.7.0](https://github.com/glennib/envoke/compare/v1.6.0...v1.7.0) - 2026-02-17

### Added

- expand template meta contexts with tags, overrides, and timestamp

## [1.6.0](https://github.com/glennib/envoke/compare/v1.5.0...v1.6.0) - 2026-02-17

### Added

- add `meta` object to value source template context

## [1.5.0](https://github.com/glennib/envoke/compare/v1.4.1...v1.5.0) - 2026-02-13

### Added

- add --completions flag for shell completion generation

## [1.4.1](https://github.com/glennib/envoke/compare/v1.4.0...v1.4.1) - 2026-02-12

### Other

- add mise with github backend as the primary install method

## [1.4.0](https://github.com/glennib/envoke/compare/v1.3.0...v1.4.0) - 2026-02-12

### Added

- unify template filters across variable and output templates

## [1.3.0](https://github.com/glennib/envoke/compare/v1.2.0...v1.3.0) - 2026-02-12

### Added

- add --list-everything flag and make list flags mutually exclusive

## [1.2.0](https://github.com/glennib/envoke/compare/v1.1.1...v1.2.0) - 2026-02-12

### Added

- add --all-tags CLI flag to include all tagged variables

## [1.1.1](https://github.com/glennib/envoke/compare/v1.1.0...v1.1.1) - 2026-02-11

### Other

- improve documentation across codebase

## [1.1.0](https://github.com/glennib/envoke/compare/v1.0.0...v1.1.0) - 2026-02-11

### Added

- add --list-environments, --list-overrides, --list-tags flags

### Other

- replace Source struct with enum and switch to serde_yml

## [1.0.0](https://github.com/glennib/envoke/compare/v0.1.6...v1.0.0) - 2026-02-11

First stable release. Envoke resolves variables from a declarative YAML
configuration file. The default output is shell-safe environment variable
assignments, but custom output templates are also supported.

### Features

- **Five source types**: `literal` (fixed values), `cmd` (run a command),
  `sh` (run a shell script), `template` (Jinja2 with variable interpolation),
  and `skip` (omit a variable from output).
- **Per-environment sources**: define different sources per environment name
  with a `default` fallback.
- **Tag-based conditional inclusion**: variables can carry `tags`; untagged
  variables are always included, tagged variables require an explicit `--tag`
  match (OR semantics).
- **Named overrides** (`--override`): per-variable alternative source sets
  with a 4-level fallback chain (override env, override default, base env,
  base default). Multiple overrides allowed on disjoint variables; conflicting
  overrides on the same variable are rejected.
- **Dependency resolution**: templates reference other variables via
  `{{ VAR }}`; dependencies are topologically sorted (Kahn's algorithm) and
  cycles are detected with full chain reporting before any execution.
- **Output formats**: built-in default (`VAR='value'`), built-in export
  (`export VAR='value'` via `--prepend-export`), or a custom Jinja2 template
  file (`--template`). Output includes an `@generated` header with invocation
  and timestamp. Variables are sorted alphabetically.
- **Custom template context**: templates receive `variables` (with value and
  description), `v` (flat name-to-value map), and `meta` (timestamp,
  invocation, environment, config file path).
- **Filters**: `urlencode` in variable templates; `shell_escape` in output
  templates.
- **JSON Schema generation** (`--schema`): produces a JSON Schema for
  `envoke.yaml` for editor autocompletion and validation.
- **Shell safety**: values are single-quoted with embedded quotes escaped.
- **Comprehensive error reporting**: all errors collected and reported
  together (not fail-fast), with 8 structured error kinds including cycle
  chains, conflicting overrides, unknown references, and command failures.
- **CLI flags**: `-c` (config path), `-o` (output file), `-t/--tag`,
  `-O/--override`, `--prepend-export`, `--template`, `--schema`,
  `-q/--quiet`, `--version`.

### Changes since 0.1.6

#### Added

- add --quiet flag to suppress status messages
- add --version flag

#### Fixed

- update schema file
- make --schema respect -o flag
- include environment in cycle and reference errors
- reject empty cmd source
- use actual config path in parse error message
- correct template doc comment and regenerate schema

#### Other

- fmt
- update installation instructions in README

## [0.1.6](https://github.com/glennib/envoke/compare/v0.1.5...v0.1.6) - 2026-02-11

### Other

- improve readme and cargo description
- remove deprecation from --prepend-export
- improve readme
- improve env examples

## [0.1.5](https://github.com/glennib/envoke/compare/v0.1.4...v0.1.5) - 2026-02-11

### Added

- add template-based output rendering with --template flag

## [0.1.4](https://github.com/glennib/envoke/compare/v0.1.3...v0.1.4) - 2026-02-11

### Added

- include @generated header in stdout output
- add --override flag for per-variable source overrides

### Other

- update CLAUDE.md and README.md
- add example file

## [0.1.3](https://github.com/glennib/envoke/compare/v0.1.2...v0.1.3) - 2026-02-10

### Fixed

- tagged variables require explicit opt-in via --tag

## [0.1.2](https://github.com/glennib/envoke/compare/v0.1.1...v0.1.2) - 2026-02-10

### Added

- add tag-based conditional inclusion of variables

### Fixed

- *(ci)* sort schema prior to writing/checking

## [0.1.1](https://github.com/glennib/envoke/compare/v0.1.0...v0.1.1) - 2026-02-10

### Added

- add schema to repository

### Other

- add yaml-language-server schema location at github to readme

## [0.1.0](https://github.com/glennib/envoke/releases/tag/v0.1.0) - 2026-02-10

### Added

- add envoke tool

### Other

- add CLAUDE.md
- add README.md
- repo scaffolding

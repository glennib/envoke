# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Envoke is a CLI tool that resolves environment variables from a declarative YAML configuration file (`envoke.yaml`). It supports multiple value sources (literal, command execution, shell scripts, Jinja2 templates with variable interpolation), tag-based conditional inclusion, named overrides for per-variable source alternatives, topologically sorts variables to resolve dependencies, and outputs portable `.env`-format lines by default.

## Build & Development Commands

This project uses `mise` as a task runner. Install mise first, then tools via `mise install`.

| Task | Command |
|------|---------|
| Build (release) | `mise run build` |
| Run tests | `mise run test` |
| Format code | `mise run fmt` |
| Format check | `mise run fmt:check` |
| Lint | `mise run clippy` |
| All CI checks | `mise run ci` |
| Install locally | `mise run install` |

Run a single test: `cargo nextest run -E 'test(test_name)'`

Formatting uses nightly features (`rustfmt.toml` has `style_edition = "2024"`). Use `mise run fmt:nightly` / `mise run fmt:check:nightly` when stable rustfmt doesn't support the options.

## Architecture

The codebase is a single Rust binary with five modules:

- **`main.rs`** -- CLI (clap) with a subcommand grammar: `render` (alias `r`) prints/writes resolved vars, `exec` (alias `x`) execs a command with them overlaid, `meta <environments|tags|overrides|all>` enumerates config dimensions, `schema` prints the JSON Schema, `completions <SHELL>` prints shell completions (via `clap_complete`). Global flags (`-c/--config`, `-q/--quiet`, `--no-parallel`, `-t/--tag`, `--all-tags`, `-O/--override`, `--log`) are declared with `global = true` on the root and may appear before *or* after the subcommand; the repeatable `-t/--tag` and `-O/--override` have last-write-wins semantics when split across the subcommand boundary. `render`-only flags: `-o/--output`, `-f/--format` (presets: dotenv [default], shell-export, json, yaml, k8s-secret, github-actions, terraform-tfvars), `--template`. `exec`-only flag: `--unset-omitted`. `exec` collects a trailing `-- <command>...` via clap `last = true` + `num_args = 1..` + `allow_hyphen_values`. Both `render` and `exec` read `ENVOKE_ENV` as a fallback for the `<env>` positional. `--log <FILTER>` (env `ENVOKE_LOG`) sets the tracing `EnvFilter` for stderr diagnostics; it defaults to `warn` (independent of `--quiet`), is validated at parse time, and the subscriber is installed after `Cli::parse()`. Log lines have no timestamp, and ANSI colors only when stderr is a terminal.
- **`config.rs`** -- Data model: `Config` (top-level), `Variable` (per-env sources + optional default/description/tags/overrides), `Override` (alternative default/envs sources), `Source` enum (literal/cmd/sh/template/skip). The `skip` variant is a unit variant; its YAML surface is the bare string `skip` (not `skip: true`). `cmd` and `sh` hold `CmdSource` / `ShSource`, with hand-written `Deserialize` (short form, or a map with `args`/`script` plus `vars`) and `JsonSchema` (`anyOf` of both forms). `Config::from_yaml()` parses via `serde-saphyr` and rejects duplicate keys; `main.rs` renders parse errors with saphyr's `UserMessageFormatter`. Derives `JsonSchema` via `schemars`. Unknown keys are errors: `Variable`, `Override` and the map forms use `deny_unknown_fields`; `Config` deserializes through a private `RawConfig` (`serde(from)`) whose flattened `Extensions` rejects top-level keys other than `variables` and `x-*` (ignored, for YAML anchors).
- **`resolve.rs`** -- Core logic. `resolve_all()` picks per-environment sources (with default fallback and override 4-level fallback chain), groups variables into dependency levels via Kahn's algorithm (`topological_levels`; edges come from template references and `cmd`/`sh` `vars`) and resolves one level at a time: literals and templates on the main thread, the level's `cmd:` / `sh:` sources in a bounded worker pool (`MAX_EXTERNAL_JOBS = 8`) built on `std::thread::scope` + `mpsc` + `Mutex<Receiver>` — no new deps. `run_external()` spawns them with `ENVOKE_ENV`, `ENVOKE_TAGS` and `ENVOKE_OVERRIDES` set (comma-separated), mirroring `meta`, plus each listed `vars` entry. `--no-parallel` collapses to sequential resolution in topological order. Template rendering uses `minijinja` with all built-in filters, `urlencode`, `shell_escape`, and `dotenv_escape` (both imported from `render.rs`). A `TemplateMeta` struct provides a `meta` object (with `environment`, `tags`, `overrides`, `timestamp`) to value source templates.
- **`render.rs`** -- Output rendering via minijinja templates. Exposes `RenderContext`/`Meta` structs (Meta includes `timestamp`, `invocation`, `invocation_args`, `environment`, `config_file`, `tags`, `overrides`), a `Format` enum (derives `clap::ValueEnum`) holding the seven built-in presets (`Dotenv` is the default), `render_format()` for preset dispatch, `render_custom()` for `--template`, and two `pub(crate)` filters: `shell_escape` (escapes `'` as `'\''` for POSIX single-quoted strings) and `dotenv_escape` (returns a fully-quoted `.env` token — single-quoted when safe, else double-quoted with conservative escapes `\\`, `\"`, `\$`, `\n`; `$` never expands at the consumer). All filters (built-ins, `urlencode`, `shell_escape`, `dotenv_escape`) are available in both variable and output templates. Built-in templates (`shell-export.j2`, `dotenv.j2`, `json.j2`, `yaml.j2`, `k8s-secret.j2`, `github-actions.j2`, `terraform-tfvars.j2`) live in `src/templates/` and are compiled in via `include_str!`.
- **`exec.rs`** -- Subprocess exec for the `envoke exec <env> -- <cmd>` subcommand. `exec_command()` builds a `std::process::Command` with overlay semantics (inherit parent env, layer resolved vars on top via `Command::env` — no `env_clear`). With `--unset-omitted`, `omitted_names()` (config-declared names missing from the resolved set: skipped or tag-excluded) are removed via `Command::env_remove` before the overlay. On Unix, calls `CommandExt::exec` to replace envoke's process image; on other platforms, spawns, waits, and propagates the exit code.
- **`error.rs`** -- `ResolveError` with structured `ResolveErrorKind` variants (8 types including cycle detection with chain and conflicting overrides).

## Code Style

- Clippy pedantic lints are enabled as warnings (`[lints.clippy] pedantic = "warn"`)
- Rustfmt: `imports_granularity = "Item"`, `group_imports = "StdExternalCrate"`, Unix newlines
- Rust edition 2024

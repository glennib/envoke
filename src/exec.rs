//! Exec a subprocess with resolved variables overlaid on the current
//! process environment.

use std::collections::HashSet;
use std::process::Command;

use miette::Context;
use miette::IntoDiagnostic;

use crate::config::Config;
use crate::resolve::Resolved;

/// Names of variables declared in `config` that are absent from `resolved`:
/// those whose selected source is `skip` and those excluded by the tag filter.
pub fn omitted_names<'a>(config: &'a Config, resolved: &[Resolved]) -> Vec<&'a str> {
    let resolved: HashSet<&str> = resolved.iter().map(|r| r.name.as_str()).collect();
    config
        .variables
        .keys()
        .map(String::as_str)
        .filter(|name| !resolved.contains(name))
        .collect()
}

/// Build a `Command` whose environment is the current process env minus
/// `unset`, plus the resolved variables overlaid on top (resolved values win
/// on name collisions). Stdio is inherited.
///
/// Split from `exec_command` so the env-assembly is testable without spawning.
fn build_command(program: &str, args: &[String], resolved: &[Resolved], unset: &[&str]) -> Command {
    let mut command = Command::new(program);
    command.args(args);
    for name in unset {
        command.env_remove(name);
    }
    for r in resolved {
        command.env(&r.name, &r.value);
    }
    command
}

/// Exec `cmd[0] cmd[1..]` with `resolved` overlaid on the current environment
/// and the variables named in `unset` removed from it.
///
/// On Unix this replaces envoke's process image via `execvp` — the child
/// inherits PID, TTY, signal disposition, and file descriptors; this function
/// only returns if the exec syscall itself fails. On non-Unix, envoke spawns
/// the child, waits for it, and terminates with the child's exit code (this
/// path is best-effort; Unix is the primary target).
pub fn exec_command(cmd: &[String], resolved: &[Resolved], unset: &[&str]) -> miette::Result<()> {
    debug_assert!(!cmd.is_empty(), "exec_command called with empty cmd");
    let program = &cmd[0];
    let args = &cmd[1..];
    let mut command = build_command(program, args, resolved, unset);

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let err = command.exec();
        Err(err)
            .into_diagnostic()
            .with_context(|| format!("failed to exec `{program}`"))
    }

    #[cfg(not(unix))]
    {
        let status = command
            .spawn()
            .into_diagnostic()
            .with_context(|| format!("failed to spawn `{program}`"))?
            .wait()
            .into_diagnostic()
            .with_context(|| format!("failed to wait for `{program}`"))?;
        std::process::exit(status.code().unwrap_or(1));
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;

    fn resolved(name: &str, value: &str) -> Resolved {
        Resolved {
            name: name.to_owned(),
            value: value.to_owned(),
            description: None,
        }
    }

    #[test]
    fn build_command_sets_resolved_env_entries() {
        let resolved = vec![resolved("FOO", "bar"), resolved("BAZ", "qux")];
        let cmd = build_command("true", &[], &resolved, &[]);
        let envs: Vec<_> = cmd
            .get_envs()
            .map(|(k, v)| (k.to_owned(), v.map(OsStr::to_owned)))
            .collect();
        assert_eq!(envs.len(), 2);
        assert!(
            envs.iter()
                .any(|(k, v)| k == "FOO" && v.as_deref() == Some(OsStr::new("bar")))
        );
        assert!(
            envs.iter()
                .any(|(k, v)| k == "BAZ" && v.as_deref() == Some(OsStr::new("qux")))
        );
    }

    #[test]
    fn build_command_overlay_does_not_clear_inherited_env() {
        // `Command::env` adds/overrides entries without wiping inherited ones.
        // We verify indirectly: get_envs() reports only explicit modifications,
        // so a command with no resolved vars has zero env modifications (i.e.,
        // PATH/HOME/... pass through untouched to the child).
        let cmd = build_command("true", &[], &[], &[]);
        assert_eq!(cmd.get_envs().count(), 0);
    }

    #[test]
    fn build_command_passes_args_through() {
        let cmd = build_command("echo", &["hello".to_owned(), "world".to_owned()], &[], &[]);
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, vec![OsStr::new("hello"), OsStr::new("world")]);
    }

    #[cfg(unix)]
    #[test]
    fn spawn_inherits_parent_path_and_applies_overlay() {
        // End-to-end sanity: spawn a subprocess (not exec, which would replace
        // the test harness) and verify that PATH comes through from the parent
        // and that a resolved variable is visible to the child.
        let resolved = vec![resolved("ENVOKE_TEST_VAR", "overlaid")];
        let mut cmd = build_command(
            "sh",
            &[
                "-c".to_owned(),
                "printf '%s|%s' \"${PATH:-MISSING}\" \"${ENVOKE_TEST_VAR:-MISSING}\"".to_owned(),
            ],
            &resolved,
            &[],
        );
        let output = cmd.output().expect("spawn sh");
        assert!(output.status.success());
        let stdout = String::from_utf8(output.stdout).unwrap();
        let (path, foo) = stdout.split_once('|').expect("delimited output");
        assert_ne!(path, "MISSING", "PATH should be inherited from parent");
        assert!(!path.is_empty(), "PATH should be non-empty");
        assert_eq!(foo, "overlaid");
    }

    #[cfg(unix)]
    #[test]
    fn spawn_overrides_parent_env_for_same_name() {
        // Overlay semantics: when the parent env has VAR=X and resolved has
        // VAR=Y, the child sees VAR=Y. We target a variable cargo already
        // sets for test binaries (`CARGO_MANIFEST_DIR`) so we only read
        // env (safe) and never mutate the process-wide `environ` (which
        // would race with other threads under parallel test execution).
        let inherited =
            std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR for tests");
        assert_ne!(inherited, "from-resolved", "inherited sentinel collision");
        let resolved = vec![resolved("CARGO_MANIFEST_DIR", "from-resolved")];
        let mut cmd = build_command(
            "sh",
            &[
                "-c".to_owned(),
                "printf '%s' \"${CARGO_MANIFEST_DIR:-MISSING}\"".to_owned(),
            ],
            &resolved,
            &[],
        );
        let output = cmd.output().expect("spawn sh");
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(stdout, "from-resolved");
    }

    fn parse_config(yaml: &str) -> Config {
        serde_yml::from_str(yaml).expect("valid config")
    }

    #[test]
    fn omitted_names_lists_skipped_and_tag_excluded() {
        let config = parse_config(
            "
variables:
  KEPT:
    default:
      literal: x
  SKIPPED:
    default: skip
  TAGGED_OUT:
    tags: [vault]
    default:
      literal: y
",
        );
        let resolved = vec![resolved("KEPT", "x")];
        assert_eq!(
            omitted_names(&config, &resolved),
            vec!["SKIPPED", "TAGGED_OUT"]
        );
    }

    #[test]
    fn build_command_unset_removes_and_overlay_still_applies() {
        let cmd = build_command("true", &[], &[resolved("FOO", "bar")], &["GONE"]);
        let envs: Vec<_> = cmd
            .get_envs()
            .map(|(k, v)| (k.to_owned(), v.map(OsStr::to_owned)))
            .collect();
        assert!(envs.iter().any(|(k, v)| k == "GONE" && v.is_none()));
        assert!(
            envs.iter()
                .any(|(k, v)| k == "FOO" && v.as_deref() == Some(OsStr::new("bar")))
        );
    }

    #[cfg(unix)]
    #[test]
    fn spawn_unset_hides_inherited_variable() {
        // Uses `CARGO_MANIFEST_DIR` as the inherited variable so the test only
        // reads the process env and never mutates it.
        assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_some());
        let mut cmd = build_command(
            "sh",
            &[
                "-c".to_owned(),
                "printf '%s' \"${CARGO_MANIFEST_DIR-UNSET}\"".to_owned(),
            ],
            &[],
            &["CARGO_MANIFEST_DIR"],
        );
        let output = cmd.output().expect("spawn sh");
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(stdout, "UNSET");
    }
}

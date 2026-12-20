use std::collections::BTreeMap;
use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::Deserialize;
use serde::Serialize;

/// Top-level envoke configuration, typically loaded from `envoke.yaml`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Config {
    /// Map of variable names to their definitions.
    pub variables: BTreeMap<String, Variable>,
}

/// A single environment variable with per-environment sources.
///
/// Resolution requires either an `envs` entry matching the target environment
/// or a `default`. If neither exists, resolution fails with a `NoConfig` error.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Variable {
    /// Human-readable description, rendered as a comment in output.
    pub description: Option<String>,
    /// Tags for conditional inclusion. When `--tag` flags are passed on the
    /// CLI, only variables with at least one matching tag (or no tags) are
    /// included.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Fallback source used when the requested environment has no entry in
    /// `envs`.
    #[serde(default)]
    pub default: Option<Source>,
    /// Map of environment names to value sources.
    #[serde(default)]
    pub envs: BTreeMap<String, Source>,
    /// Named overrides that can be activated via `--override` on the CLI.
    /// Each override provides alternative `default`/`envs` sources that
    /// take precedence over the base sources when active.
    #[serde(default)]
    pub overrides: BTreeMap<String, Override>,
}

/// An override provides alternative sources for a variable, activated via
/// the `--override` CLI flag.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Override {
    /// Fallback source for this override when the environment has no entry.
    #[serde(default)]
    pub default: Option<Source>,
    /// Map of environment names to value sources for this override.
    #[serde(default)]
    pub envs: BTreeMap<String, Source>,
}

/// How to obtain the value for a variable in a given environment.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// A fixed string value.
    Literal(String),
    /// A command to execute; stdout is captured with trailing whitespace
    /// stripped.
    Cmd(Vec<String>),
    /// A shell script to execute via `sh -c`; stdout is captured with trailing
    /// whitespace stripped.
    Sh(String),
    /// A minijinja (Jinja2) template string. Reference other variables with
    /// `{{ VAR_NAME }}` or metadata like `{{ meta.environment }}`.
    Template(String),
    /// Silently omit this variable from output. YAML surface: the bare string
    /// `skip` (not `skip: true`).
    Skip,
}

impl Source {
    /// Validate that the source is well-formed.
    pub fn validate(&self) -> Result<(), &'static str> {
        match self {
            Self::Cmd(args) if args.is_empty() => Err("`cmd` must have at least one element"),
            _ => Ok(()),
        }
    }
}

impl Config {
    /// Parse a configuration from YAML text.
    ///
    /// Duplicate mapping keys are accepted and the last occurrence wins.
    pub fn from_yaml(yaml: &str) -> Result<Self, serde_saphyr::Error> {
        let options = serde_saphyr::options! {
            duplicate_keys: serde_saphyr::DuplicateKeyPolicy::LastWins,
        };
        serde_saphyr::from_str_with_options(yaml, options)
    }

    /// Returns sorted, deduplicated environment names found across all
    /// variables' `envs` maps and override `envs` maps.
    pub fn environments(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for var in self.variables.values() {
            set.extend(var.envs.keys().cloned());
            for ovr in var.overrides.values() {
                set.extend(ovr.envs.keys().cloned());
            }
        }
        set.into_iter().collect()
    }

    /// Returns sorted, deduplicated override names found across all variables.
    pub fn override_names(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for var in self.variables.values() {
            set.extend(var.overrides.keys().cloned());
        }
        set.into_iter().collect()
    }

    /// Returns sorted, deduplicated tag names found across all variables.
    pub fn tag_names(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for var in self.variables.values() {
            set.extend(var.tags.iter().cloned());
        }
        set.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source_literal(val: &str) -> Source {
        Source::Literal(val.to_string())
    }

    fn make_config(variables: Vec<(&str, Variable)>) -> Config {
        Config {
            variables: variables
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
        }
    }

    /// Fenced ```yaml blocks in README.md. Blocks that hold only variable
    /// definitions are wrapped in `variables:` so they parse as a `Config`;
    /// a block starting with `# envoke.yaml` presents itself as a whole file
    /// and is never wrapped. Blocks whose body is a `# ...` placeholder are
    /// skipped.
    fn readme_yaml_blocks() -> Vec<(usize, String)> {
        let readme = include_str!("../README.md");
        let mut blocks = Vec::new();
        let mut current: Option<(usize, Vec<&str>)> = None;
        for (idx, line) in readme.lines().enumerate() {
            match &mut current {
                None if line.trim_end() == "```yaml" => current = Some((idx + 2, Vec::new())),
                None => {}
                Some((start, body)) if line.trim_end() == "```" => {
                    blocks.push((*start, body.join("\n")));
                    current = None;
                }
                Some((_, body)) => body.push(line),
            }
        }
        blocks
            .into_iter()
            .filter(|(_, body)| !body.lines().any(|l| l.trim() == "# ..."))
            .map(|(start, body)| {
                if body.starts_with("# envoke.yaml") || body.lines().any(|l| l == "variables:") {
                    (start, body)
                } else {
                    let indented: Vec<String> = body.lines().map(|l| format!("  {l}")).collect();
                    (start, format!("variables:\n{}", indented.join("\n")))
                }
            })
            .collect()
    }

    #[test]
    fn readme_yaml_examples_parse() {
        let blocks = readme_yaml_blocks();
        assert!(blocks.len() >= 10, "expected README yaml examples");
        for (line, yaml) in blocks {
            if let Err(e) = Config::from_yaml(&yaml) {
                panic!("README.md yaml block at line {line} does not parse: {e}\n{yaml}");
            }
        }
    }

    fn parse_default(source_yaml: &str) -> Result<Option<Source>, String> {
        let yaml = format!("variables:\n  A:\n    default:\n{source_yaml}");
        Config::from_yaml(&yaml)
            .map(|mut c| c.variables.remove("A").unwrap().default)
            .map_err(|e| e.to_string())
    }

    fn literal_of(source: Option<Source>) -> String {
        match source {
            Some(Source::Literal(s)) => s,
            other => panic!("expected literal, got {other:?}"),
        }
    }

    #[test]
    fn parses_every_source_kind() {
        let config = Config::from_yaml(
            "variables:
  A:
    description: d
    tags: [t]
    default:
      literal: a
    envs:
      cmd_env:
        cmd: [echo, hi]
      sh_env:
        sh: echo hi
      tmpl_env:
        template: '{{ B }}'
      skip_env: skip
    overrides:
      o:
        default: skip
        envs:
          sh_env:
            literal: o
",
        )
        .unwrap();
        let a = &config.variables["A"];
        assert_eq!(a.description.as_deref(), Some("d"));
        assert_eq!(a.tags, ["t"]);
        assert!(matches!(&a.default, Some(Source::Literal(s)) if s == "a"));
        assert!(matches!(&a.envs["cmd_env"], Source::Cmd(v) if v == &["echo", "hi"]));
        assert!(matches!(&a.envs["sh_env"], Source::Sh(s) if s == "echo hi"));
        assert!(matches!(&a.envs["tmpl_env"], Source::Template(s) if s == "{{ B }}"));
        assert!(matches!(a.envs["skip_env"], Source::Skip));
        let o = &a.overrides["o"];
        assert!(matches!(o.default, Some(Source::Skip)));
        assert!(matches!(&o.envs["sh_env"], Source::Literal(s) if s == "o"));
    }

    #[test]
    fn unquoted_scalars_in_literal_are_kept_as_written() {
        for (yaml, expected) in [
            ("5432", "5432"),
            ("true", "true"),
            ("yes", "yes"),
            ("off", "off"),
            ("1.50", "1.50"),
            ("0755", "0755"),
        ] {
            let source = parse_default(&format!("      literal: {yaml}\n")).unwrap();
            assert_eq!(literal_of(source), expected, "literal: {yaml}");
        }
    }

    #[test]
    fn block_scalar_literal_keeps_newlines() {
        let source = parse_default("      literal: |\n        l1\n        l2\n").unwrap();
        assert_eq!(literal_of(source), "l1\nl2\n");
    }

    #[test]
    fn rejects_malformed_sources() {
        for (name, yaml) in [
            ("null literal", "      literal: ~\n"),
            ("skip with a value", "      skip: true\n"),
            ("two source keys", "      literal: a\n      sh: b\n"),
            ("unknown source kind", "      shell: a\n"),
            ("cmd as a string", "      cmd: echo\n"),
        ] {
            assert!(parse_default(yaml).is_err(), "{name} should be rejected");
        }
    }

    #[test]
    fn unknown_source_kind_error_names_the_variants() {
        let err = parse_default("      shell: a\n").unwrap_err();
        assert!(err.contains("unknown variant `shell`"), "{err}");
        assert!(err.contains("`literal`"), "{err}");
    }

    #[test]
    fn anchors_and_merge_keys_are_resolved() {
        let config = Config::from_yaml(
            "variables:
  A: &base
    description: shared
    default: &src
      literal: a
  B:
    <<: *base
    tags: [b]
  C:
    default: *src
",
        )
        .unwrap();
        let b = &config.variables["B"];
        assert_eq!(b.description.as_deref(), Some("shared"));
        assert_eq!(b.tags, ["b"]);
        assert!(matches!(&b.default, Some(Source::Literal(s)) if s == "a"));
        assert!(matches!(&config.variables["C"].default, Some(Source::Literal(s)) if s == "a"));
    }

    #[test]
    fn duplicate_keys_last_wins() {
        let config = Config::from_yaml(
            "variables:
  A:
    default:
      literal: first
  A:
    default:
      literal: second
",
        )
        .unwrap();
        assert!(
            matches!(&config.variables["A"].default, Some(Source::Literal(s)) if s == "second")
        );
    }

    #[test]
    fn empty_and_missing_variables() {
        assert!(
            Config::from_yaml("variables: {}\n")
                .unwrap()
                .variables
                .is_empty()
        );
        assert!(Config::from_yaml("variables:\n").is_err());
        assert!(Config::from_yaml("{}\n").is_err());
    }

    #[test]
    fn environments_from_envs_and_overrides() {
        let config = make_config(vec![(
            "VAR",
            Variable {
                description: None,
                tags: vec![],
                default: None,
                envs: BTreeMap::from([
                    ("prod".to_string(), source_literal("a")),
                    ("staging".to_string(), source_literal("b")),
                ]),
                overrides: BTreeMap::from([(
                    "ovr".to_string(),
                    Override {
                        default: None,
                        envs: BTreeMap::from([
                            ("staging".to_string(), source_literal("c")),
                            ("dev".to_string(), source_literal("d")),
                        ]),
                    },
                )]),
            },
        )]);
        assert_eq!(config.environments(), vec!["dev", "prod", "staging"]);
    }

    #[test]
    fn environments_empty() {
        let config = make_config(vec![(
            "VAR",
            Variable {
                description: None,
                tags: vec![],
                default: Some(source_literal("x")),
                envs: BTreeMap::new(),
                overrides: BTreeMap::new(),
            },
        )]);
        assert_eq!(config.environments(), Vec::<String>::new());
    }

    #[test]
    fn override_names_collected_and_deduped() {
        let config = make_config(vec![
            (
                "A",
                Variable {
                    description: None,
                    tags: vec![],
                    default: None,
                    envs: BTreeMap::new(),
                    overrides: BTreeMap::from([
                        (
                            "fast".to_string(),
                            Override {
                                default: Some(source_literal("x")),
                                envs: BTreeMap::new(),
                            },
                        ),
                        (
                            "slow".to_string(),
                            Override {
                                default: Some(source_literal("y")),
                                envs: BTreeMap::new(),
                            },
                        ),
                    ]),
                },
            ),
            (
                "B",
                Variable {
                    description: None,
                    tags: vec![],
                    default: None,
                    envs: BTreeMap::new(),
                    overrides: BTreeMap::from([(
                        "fast".to_string(),
                        Override {
                            default: Some(source_literal("z")),
                            envs: BTreeMap::new(),
                        },
                    )]),
                },
            ),
        ]);
        assert_eq!(config.override_names(), vec!["fast", "slow"]);
    }

    #[test]
    fn override_names_empty() {
        let config = make_config(vec![(
            "VAR",
            Variable {
                description: None,
                tags: vec![],
                default: Some(source_literal("x")),
                envs: BTreeMap::new(),
                overrides: BTreeMap::new(),
            },
        )]);
        assert_eq!(config.override_names(), Vec::<String>::new());
    }

    #[test]
    fn tag_names_collected_and_deduped() {
        let config = make_config(vec![
            (
                "A",
                Variable {
                    description: None,
                    tags: vec!["oauth".to_string(), "vault".to_string()],
                    default: None,
                    envs: BTreeMap::new(),
                    overrides: BTreeMap::new(),
                },
            ),
            (
                "B",
                Variable {
                    description: None,
                    tags: vec!["vault".to_string(), "db".to_string()],
                    default: None,
                    envs: BTreeMap::new(),
                    overrides: BTreeMap::new(),
                },
            ),
        ]);
        assert_eq!(config.tag_names(), vec!["db", "oauth", "vault"]);
    }

    #[test]
    fn tag_names_empty() {
        let config = make_config(vec![(
            "VAR",
            Variable {
                description: None,
                tags: vec![],
                default: Some(source_literal("x")),
                envs: BTreeMap::new(),
                overrides: BTreeMap::new(),
            },
        )]);
        assert_eq!(config.tag_names(), Vec::<String>::new());
    }
}

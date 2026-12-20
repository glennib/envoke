use std::collections::BTreeMap;
use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::Deserialize;
use serde::Serialize;

/// Top-level envoke configuration, typically loaded from `envoke.yaml`.
///
/// Apart from `variables`, only keys starting with `x-` are allowed; envoke
/// ignores them, so they can hold YAML anchors shared between variables.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(from = "RawConfig")]
pub struct Config {
    /// Map of variable names to their definitions.
    pub variables: BTreeMap<String, Variable>,
}

/// Top-level envoke configuration, typically loaded from `envoke.yaml`.
///
/// Apart from `variables`, only keys starting with `x-` are allowed; envoke
/// ignores them, so they can hold YAML anchors shared between variables.
#[derive(Deserialize, JsonSchema)]
#[schemars(
    rename = "Config",
    extend("patternProperties" = { "^x-": {} }, "additionalProperties" = false)
)]
struct RawConfig {
    /// Map of variable names to their definitions.
    variables: BTreeMap<String, Variable>,
    #[serde(flatten)]
    #[schemars(skip)]
    _extensions: Extensions,
}

impl From<RawConfig> for Config {
    fn from(raw: RawConfig) -> Self {
        Self {
            variables: raw.variables,
        }
    }
}

/// The `x-` keys of a [`RawConfig`]. Deserializing it fails on any other
/// key, which is how unknown top-level keys are rejected: `flatten` can't be
/// combined with `deny_unknown_fields`.
struct Extensions;

impl<'de> Deserialize<'de> for Extensions {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;

        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = Extensions;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a map of `x-` prefixed keys")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Extensions, A::Error> {
                while let Some(key) = map.next_key::<String>()? {
                    if !key.starts_with("x-") {
                        return Err(serde::de::Error::custom(format!(
                            "unknown field `{key}`, expected `variables` or a key starting with `x-`"
                        )));
                    }
                    map.next_value::<serde::de::IgnoredAny>()?;
                }
                Ok(Extensions)
            }
        }

        deserializer.deserialize_map(Visitor)
    }
}

/// A single environment variable with per-environment sources.
///
/// Resolution requires either an `envs` entry matching the target environment
/// or a `default`. If neither exists, resolution fails with a `NoConfig` error.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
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
#[serde(deny_unknown_fields)]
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
    Cmd(CmdSource),
    /// A shell script to execute via `sh -c`; stdout is captured with trailing
    /// whitespace stripped.
    Sh(ShSource),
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
            Self::Cmd(cmd) if cmd.args.is_empty() => Err("`cmd` must have at least one element"),
            _ => Ok(()),
        }
    }
}

/// A `cmd` source. YAML surface: either the argument list
/// (`cmd: [git, rev-parse, HEAD]`) or a map with `args` and `vars`.
#[derive(Debug, Clone, Serialize)]
pub struct CmdSource {
    /// The executable followed by its arguments.
    pub args: Vec<String>,
    /// Variables resolved before the command runs and passed to it as
    /// environment variables of the same name.
    pub vars: Vec<String>,
}

/// An `sh` source. YAML surface: either the script (`sh: date -u`) or a map
/// with `script` and `vars`.
#[derive(Debug, Clone, Serialize)]
pub struct ShSource {
    /// The script, run via `sh -c`.
    pub script: String,
    /// Variables resolved before the script runs and passed to it as
    /// environment variables of the same name.
    pub vars: Vec<String>,
}

/// Map form of a `cmd` source.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CmdSourceMap {
    /// The executable followed by its arguments.
    args: Vec<String>,
    /// Other variables to resolve first and pass to the command as
    /// environment variables of the same name.
    #[serde(default)]
    vars: Vec<String>,
}

/// Map form of an `sh` source.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ShSourceMap {
    /// The script, run via `sh -c`.
    script: String,
    /// Other variables to resolve first and pass to the script as
    /// environment variables of the same name.
    #[serde(default)]
    vars: Vec<String>,
}

impl<'de> Deserialize<'de> for CmdSource {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;

        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = CmdSource;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a list of command arguments, or a map with `args` and `vars`")
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                seq: A,
            ) -> Result<CmdSource, A::Error> {
                let args = Vec::deserialize(serde::de::value::SeqAccessDeserializer::new(seq))?;
                Ok(CmdSource {
                    args,
                    vars: Vec::new(),
                })
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                map: A,
            ) -> Result<CmdSource, A::Error> {
                let CmdSourceMap { args, vars } =
                    CmdSourceMap::deserialize(serde::de::value::MapAccessDeserializer::new(map))?;
                Ok(CmdSource { args, vars })
            }
        }

        deserializer.deserialize_any(Visitor)
    }
}

impl<'de> Deserialize<'de> for ShSource {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;

        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = ShSource;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a shell script, or a map with `script` and `vars`")
            }

            fn visit_str<E: serde::de::Error>(self, script: &str) -> Result<ShSource, E> {
                Ok(ShSource {
                    script: script.to_owned(),
                    vars: Vec::new(),
                })
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<ShSource, A::Error> {
                let ShSourceMap { script, vars } =
                    ShSourceMap::deserialize(serde::de::value::MapAccessDeserializer::new(map))?;
                Ok(ShSource { script, vars })
            }
        }

        deserializer.deserialize_any(Visitor)
    }
}

impl JsonSchema for CmdSource {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "CmdSource".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "anyOf": [
                {
                    "description": "The executable followed by its arguments.",
                    "type": "array",
                    "items": { "type": "string" }
                },
                generator.subschema_for::<CmdSourceMap>()
            ]
        })
    }
}

impl JsonSchema for ShSource {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "ShSource".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "anyOf": [
                {
                    "description": "The script, run via `sh -c`.",
                    "type": "string"
                },
                generator.subschema_for::<ShSourceMap>()
            ]
        })
    }
}

impl Config {
    /// Parse a configuration from YAML text.
    ///
    /// Duplicate mapping keys are an error.
    pub fn from_yaml(yaml: &str) -> Result<Self, serde_saphyr::Error> {
        let options = serde_saphyr::options! {
            duplicate_keys: serde_saphyr::DuplicateKeyPolicy::Error,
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
        assert!(
            matches!(&a.envs["cmd_env"], Source::Cmd(c) if c.args == ["echo", "hi"] && c.vars.is_empty())
        );
        assert!(
            matches!(&a.envs["sh_env"], Source::Sh(s) if s.script == "echo hi" && s.vars.is_empty())
        );
        assert!(matches!(&a.envs["tmpl_env"], Source::Template(s) if s == "{{ B }}"));
        assert!(matches!(a.envs["skip_env"], Source::Skip));
        let o = &a.overrides["o"];
        assert!(matches!(o.default, Some(Source::Skip)));
        assert!(matches!(&o.envs["sh_env"], Source::Literal(s) if s == "o"));
    }

    #[test]
    fn parses_cmd_and_sh_map_forms() {
        let config = Config::from_yaml(
            "variables:
  A:
    envs:
      c:
        cmd:
          args: [psql, -h]
          vars: [DB_HOST]
      s:
        sh:
          script: echo \"$DB_HOST\"
          vars: [DB_HOST, DB_PORT]
      s_no_vars:
        sh:
          script: date
",
        )
        .unwrap();
        let envs = &config.variables["A"].envs;
        assert!(
            matches!(&envs["c"], Source::Cmd(c) if c.args == ["psql", "-h"] && c.vars == ["DB_HOST"])
        );
        assert!(matches!(&envs["s"], Source::Sh(s)
            if s.script == "echo \"$DB_HOST\"" && s.vars == ["DB_HOST", "DB_PORT"]));
        assert!(
            matches!(&envs["s_no_vars"], Source::Sh(s) if s.script == "date" && s.vars.is_empty())
        );
    }

    #[test]
    fn cmd_arguments_keep_unquoted_scalars_as_written() {
        let source = parse_default("      cmd: [sleep, 1, true]\n").unwrap();
        assert!(matches!(source, Some(Source::Cmd(c)) if c.args == ["sleep", "1", "true"]));
    }

    #[test]
    fn rejects_malformed_cmd_and_sh_maps() {
        for (name, yaml) in [
            ("sh map without script", "      sh:\n        vars: [B]\n"),
            (
                "sh map with unknown key",
                "      sh:\n        scirpt: date\n",
            ),
            ("cmd map without args", "      cmd:\n        vars: [B]\n"),
            (
                "cmd map with unknown key",
                "      cmd:\n        args: [a]\n        var: [B]\n",
            ),
            (
                "vars as a string",
                "      sh:\n        script: date\n        vars: B\n",
            ),
        ] {
            assert!(parse_default(yaml).is_err(), "{name} should be rejected");
        }
        let err = parse_default("      sh:\n        scirpt: date\n").unwrap_err();
        assert!(err.contains("unknown field `scirpt`"), "{err}");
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
    fn rejects_duplicate_keys() {
        for (name, yaml) in [
            (
                "variable",
                "variables:\n  A:\n    default: skip\n  A:\n    default: skip\n",
            ),
            (
                "environment",
                "variables:\n  A:\n    envs:\n      prod: skip\n      prod: skip\n",
            ),
            (
                "field",
                "variables:\n  A:\n    default: skip\n    default: skip\n",
            ),
        ] {
            let err = Config::from_yaml(yaml).expect_err(name).to_string();
            assert!(err.contains("duplicate mapping key"), "{name}: {err}");
        }
    }

    #[test]
    fn merge_keys_may_be_overridden_by_explicit_keys() {
        // `<<` merges are not duplicates: an explicit key overrides the
        // merged one.
        let config = Config::from_yaml(
            "x-base: &base\n  description: base\n  default: skip\nvariables:\n  A:\n    <<: *base\n    description: own\n",
        )
        .unwrap();
        assert_eq!(config.variables["A"].description.as_deref(), Some("own"));
    }

    #[test]
    fn rejects_unknown_variable_and_override_keys() {
        let err = Config::from_yaml("variables:\n  A:\n    tag: [vault]\n    default: skip\n")
            .unwrap_err()
            .to_string();
        assert!(err.contains("unknown field `tag`"), "{err}");
        assert!(err.contains("line 3"), "{err}");

        let err = Config::from_yaml(
            "variables:\n  A:\n    default: skip\n    overrides:\n      o:\n        defualt: skip\n",
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("unknown field `defualt`"), "{err}");
    }

    #[test]
    fn rejects_unknown_top_level_keys() {
        let err = Config::from_yaml("variables: {}\nversion: 2\n")
            .unwrap_err()
            .to_string();
        assert!(err.contains("unknown field `version`"), "{err}");
    }

    #[test]
    fn allows_x_prefixed_top_level_keys_for_anchors() {
        let config = Config::from_yaml(
            "x-db: &db
  description: database
  default:
    literal: localhost
x-unused: [1, 2]
variables:
  DB_HOST:
    <<: *db
",
        )
        .unwrap();
        let db = &config.variables["DB_HOST"];
        assert_eq!(db.description.as_deref(), Some("database"));
        assert!(matches!(&db.default, Some(Source::Literal(s)) if s == "localhost"));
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

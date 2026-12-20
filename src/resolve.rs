use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::process::Command;
use std::sync::Mutex;
use std::sync::mpsc;

use tracing::debug;
use tracing::warn;

use crate::config::Config;
use crate::config::Source;
use crate::error::ResolveError;
use crate::error::ResolveErrorKind;

/// Upper bound on concurrent workers resolving `cmd:` / `sh:` sources.
///
/// External sources are blocking subprocess spawns, so CPU count is the wrong
/// dimension to scale by. A small constant caps OS-thread and subprocess
/// pressure on large configs while still giving real parallelism on typical
/// hardware.
const MAX_EXTERNAL_JOBS: usize = 8;

/// A successfully resolved variable with its value and optional description.
#[derive(Debug, serde::Serialize)]
pub struct Resolved {
    pub name: String,
    pub value: String,
    pub description: Option<String>,
}

/// Metadata available in value source templates as `{{ meta.<field> }}`.
///
/// Exposes `environment`, `tags`, `overrides`, and `timestamp`.
#[derive(serde::Serialize)]
struct TemplateMeta<'a> {
    environment: &'a str,
    tags: &'a [String],
    overrides: &'a [String],
    timestamp: &'a str,
}

/// Extract variable references from a minijinja template string.
fn template_references(tmpl: &str) -> Result<HashSet<String>, minijinja::Error> {
    let env = minijinja::Environment::new();
    let parsed = env.template_from_str(tmpl)?;
    Ok(parsed.undeclared_variables(false))
}

/// Topologically sort variables so dependencies are resolved before dependents.
///
/// Returns the sorted variable names, or a list of errors for cycles or unknown
/// references.
fn topological_sort(
    variables: &BTreeMap<String, Source>,
    environment: &str,
) -> Result<Vec<String>, Vec<ResolveError>> {
    let mut in_degree: HashMap<String, usize> = HashMap::new();
    let mut dependents: HashMap<String, Vec<String>> = HashMap::new();
    let mut errors = Vec::new();

    for name in variables.keys() {
        in_degree.entry(name.clone()).or_insert(0);
    }

    for (name, source) in variables {
        if let Source::Template(tmpl) = source {
            let refs = match template_references(tmpl) {
                Ok(refs) => refs,
                Err(e) => {
                    errors.push(ResolveError {
                        variable: name.clone(),
                        environment: environment.to_owned(),
                        kind: ResolveErrorKind::TemplateRender {
                            reason: e.to_string(),
                        },
                    });
                    continue;
                }
            };
            for dep in refs {
                if dep == "meta" {
                    continue;
                }
                if !variables.contains_key(&dep) {
                    errors.push(ResolveError {
                        variable: name.clone(),
                        environment: environment.to_owned(),
                        kind: ResolveErrorKind::UnknownReference { name: dep },
                    });
                    continue;
                }
                *in_degree.entry(name.clone()).or_insert(0) += 1;
                dependents.entry(dep).or_default().push(name.clone());
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    // Kahn's algorithm.
    let mut queue: VecDeque<String> = in_degree
        .iter()
        .filter(|(_, deg)| **deg == 0)
        .map(|(name, _)| name.clone())
        .collect();
    let mut queue_vec: Vec<String> = queue.drain(..).collect();
    queue_vec.sort_unstable();
    queue = queue_vec.into_iter().collect();

    let mut sorted = Vec::new();

    while let Some(name) = queue.pop_front() {
        sorted.push(name.clone());
        if let Some(deps) = dependents.get(&name) {
            let mut next = Vec::new();
            for dep in deps {
                let deg = in_degree.get_mut(dep).expect("in_degree entry must exist");
                *deg -= 1;
                if *deg == 0 {
                    next.push(dep.clone());
                }
            }
            next.sort_unstable();
            queue.extend(next);
        }
    }

    if sorted.len() != variables.len() {
        let errors = find_cycles(&in_degree, &dependents, environment);
        return Err(errors);
    }

    Ok(sorted)
}

/// Trace cycles among nodes that remain after Kahn's algorithm.
///
/// For each unvisited node with `in_degree > 0`, follows edges to find a cycle,
/// then reports the full chain (e.g. `A -> B -> C -> A`).
fn find_cycles(
    in_degree: &HashMap<String, usize>,
    dependents: &HashMap<String, Vec<String>>,
    environment: &str,
) -> Vec<ResolveError> {
    // Build a reverse map: for each node, which nodes does it depend on?
    // `dependents` maps dep -> [nodes that depend on dep], so we need the
    // inverse.
    let mut dependencies: HashMap<String, Vec<String>> = HashMap::new();
    for (dep, nodes) in dependents {
        for node in nodes {
            dependencies
                .entry(node.clone())
                .or_default()
                .push(dep.clone());
        }
    }

    let remaining: HashSet<String> = in_degree
        .iter()
        .filter(|(_, deg)| **deg > 0)
        .map(|(name, _)| name.clone())
        .collect();

    let mut visited = HashSet::new();
    let mut errors = Vec::new();

    // For each unvisited remaining node, trace a cycle.
    for start in &remaining {
        if visited.contains(start) {
            continue;
        }

        // Follow dependency edges until we revisit a node.
        let mut path = Vec::new();
        let mut current = start.clone();
        let mut path_set = HashSet::new();

        loop {
            if path_set.contains(&current) {
                // Found the cycle — extract from where `current` first appears.
                let cycle_start = path.iter().position(|n| *n == current).unwrap_or(0);
                let mut chain: Vec<String> = path[cycle_start..].to_vec();
                chain.push(current.clone());
                for node in &chain {
                    visited.insert(node.clone());
                }
                errors.push(ResolveError {
                    variable: chain[0].clone(),
                    environment: environment.to_owned(),
                    kind: ResolveErrorKind::CircularDependency { chain },
                });
                break;
            }

            path_set.insert(current.clone());
            path.push(current.clone());

            // Follow an edge to a dependency that is also in the remaining set.
            let next = dependencies
                .get(&current)
                .and_then(|deps| deps.iter().find(|d| remaining.contains(*d)));
            match next {
                Some(n) => current = n.clone(),
                None => break, // shouldn't happen for nodes in a cycle
            }
        }
    }

    errors
}

/// Run `command` (program followed by its arguments) and return its stdout
/// with trailing whitespace stripped.
///
/// The child inherits envoke's environment plus `ENVOKE_ENV`, `ENVOKE_TAGS`
/// and `ENVOKE_OVERRIDES` (comma-separated), mirroring `meta.environment`,
/// `meta.tags` and `meta.overrides` in templates.
fn run_external(
    command: Vec<String>,
    variable: &str,
    environment: &str,
    tags: &[String],
    overrides: &[String],
) -> Result<String, ResolveError> {
    let output = Command::new(&command[0])
        .args(&command[1..])
        .env("ENVOKE_ENV", environment)
        .env("ENVOKE_TAGS", tags.join(","))
        .env("ENVOKE_OVERRIDES", overrides.join(","))
        .output();
    let error = |kind| ResolveError {
        variable: variable.to_owned(),
        environment: environment.to_owned(),
        kind,
    };
    let output = match output {
        Ok(output) => output,
        Err(e) => {
            return Err(error(ResolveErrorKind::CmdFailed {
                command,
                reason: e.to_string(),
            }));
        }
    };

    if !output.status.success() {
        return Err(error(ResolveErrorKind::CmdNonZero {
            command,
            exit_code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        }));
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_owned())
}

/// Resolve a single source to its string value.
fn resolve_source(
    source: &Source,
    variable: &str,
    environment: &str,
    tags: &[String],
    overrides: &[String],
    timestamp: &str,
    resolved: &HashMap<String, String>,
) -> Result<String, ResolveError> {
    match source {
        Source::Literal(value) => {
            debug!(variable, "resolved from literal");
            Ok(value.clone())
        }
        Source::Cmd(args) => {
            debug!(variable, ?args, "executing command");
            let value = run_external(args.clone(), variable, environment, tags, overrides)?;
            debug!(variable, "resolved from command");
            Ok(value)
        }
        Source::Sh(script) => {
            debug!(variable, %script, "executing shell script");
            let command = vec!["sh".to_owned(), "-c".to_owned(), script.clone()];
            let value = run_external(command, variable, environment, tags, overrides)?;
            debug!(variable, "resolved from shell script");
            Ok(value)
        }
        Source::Template(tmpl) => {
            let mut env = minijinja::Environment::new();
            env.add_filter("shell_escape", crate::render::shell_escape);
            env.add_filter("dotenv_escape", crate::render::dotenv_escape);
            let mut ctx: BTreeMap<&str, minijinja::Value> = resolved
                .iter()
                .map(|(k, v)| (k.as_str(), minijinja::Value::from(v.as_str())))
                .collect();
            ctx.insert(
                "meta",
                minijinja::Value::from(minijinja::value::Serde(&TemplateMeta {
                    environment,
                    tags,
                    overrides,
                    timestamp,
                })),
            );
            let value = env.render_str(tmpl, ctx).map_err(|e| ResolveError {
                variable: variable.to_owned(),
                environment: environment.to_owned(),
                kind: ResolveErrorKind::TemplateRender {
                    reason: e.to_string(),
                },
            })?;
            debug!(variable, "resolved from template");
            Ok(value)
        }
        Source::Skip => unreachable!("skip sources are filtered before resolution"),
    }
}

/// Resolve all variables for the given environment.
///
/// Returns either all resolved values (in deterministic order) or all errors
/// encountered.
///
/// Variables with tags are only included when at least one of their tags is
/// passed via the `tags` parameter. Untagged variables are always included.
///
/// Active overrides select alternative sources per variable. At most one
/// active override may be defined on any given variable; conflicts are
/// reported as errors.
///
/// # Concurrency
///
/// Literals and templates always run on the main thread in topological order.
/// When `parallel` is true, `cmd:` / `sh:` sources are resolved by a bounded
/// worker pool of at most [`MAX_EXTERNAL_JOBS`] threads — so a config with N
/// external sources never spawns more than `min(N, MAX_EXTERNAL_JOBS)`
/// concurrent subprocesses. Workers pull jobs from a shared queue. When
/// `parallel` is false, external sources are resolved sequentially in
/// topological order. Errors from the parallel phase are batched (all workers
/// run to completion before any error is returned); the sequential phase
/// fails fast on the first error.
pub fn resolve_all(
    config: &Config,
    environment: &str,
    tags: &[String],
    overrides: &[String],
    timestamp: &str,
    parallel: bool,
) -> Result<Vec<Resolved>, Vec<ResolveError>> {
    let active_tags: HashSet<&str> = tags.iter().map(String::as_str).collect();
    let mut sources: BTreeMap<String, Source> = BTreeMap::new();
    let mut errors = Vec::new();

    // Track which override names are actually defined on at least one variable,
    // so we can warn about completely unknown override names.
    let mut defined_overrides: HashSet<&str> = HashSet::new();

    for (name, variable) in &config.variables {
        // Tag filtering: tagged variables require at least one matching
        // --tag flag; untagged variables are always included.
        if !variable.tags.is_empty()
            && !variable
                .tags
                .iter()
                .any(|t| active_tags.contains(t.as_str()))
        {
            debug!(variable = name.as_str(), "excluded by tag filter");
            continue;
        }

        // Collect which active overrides are defined on this variable.
        let matching: Vec<&str> = overrides
            .iter()
            .filter(|o| variable.overrides.contains_key(o.as_str()))
            .map(String::as_str)
            .collect();

        for &m in &matching {
            defined_overrides.insert(m);
        }

        if matching.len() > 1 {
            errors.push(ResolveError {
                variable: name.clone(),
                environment: environment.to_owned(),
                kind: ResolveErrorKind::ConflictingOverrides {
                    names: matching.iter().map(|s| (*s).to_owned()).collect(),
                },
            });
            continue;
        }

        let source = if matching.len() == 1 {
            let ovr = &variable.overrides[matching[0]];
            ovr.envs
                .get(environment)
                .or(ovr.default.as_ref())
                .or_else(|| variable.envs.get(environment))
                .or(variable.default.as_ref())
        } else {
            variable.envs.get(environment).or(variable.default.as_ref())
        };

        match source {
            Some(source) => {
                if let Err(msg) = source.validate() {
                    errors.push(ResolveError {
                        variable: name.clone(),
                        environment: environment.to_owned(),
                        kind: ResolveErrorKind::InvalidSource {
                            reason: msg.to_owned(),
                        },
                    });
                } else if matches!(source, Source::Skip) {
                    debug!(variable = name.as_str(), "skipped");
                } else {
                    sources.insert(name.clone(), source.clone());
                }
            }
            None => {
                errors.push(ResolveError {
                    variable: name.clone(),
                    environment: environment.to_owned(),
                    kind: ResolveErrorKind::NoConfig,
                });
            }
        }
    }

    // Warn about override names that don't appear on any variable.
    for o in overrides {
        if !defined_overrides.contains(o.as_str()) {
            warn!(name = o.as_str(), "override not defined on any variable");
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let order = topological_sort(&sources, environment)?;

    // Partition into three groups: literals (instant), external commands
    // (subprocess I/O — worth parallelizing), and templates (depend on
    // previously resolved values — must stay sequential).
    let mut literals: Vec<&String> = Vec::new();
    let mut external: Vec<&String> = Vec::new();
    let mut templates: Vec<&String> = Vec::new();

    for name in &order {
        match &sources[name.as_str()] {
            Source::Literal(_) => literals.push(name),
            Source::Cmd(_) | Source::Sh(_) => external.push(name),
            Source::Template(_) => templates.push(name),
            Source::Skip => unreachable!("skip sources are filtered before resolution"),
        }
    }

    // Resolve literals inline — no I/O, no threads needed.
    let mut resolved_values: HashMap<String, String> = HashMap::new();

    for name in &literals {
        let source = &sources[name.as_str()];
        let value = resolve_source(
            source,
            name,
            environment,
            tags,
            overrides,
            timestamp,
            &resolved_values,
        )
        .map_err(|e| vec![e])?;
        resolved_values.insert((*name).clone(), value);
    }

    // Resolve cmd/sh sources — in parallel via a bounded worker pool, or
    // sequentially if parallel resolution is disabled.
    if parallel && !external.is_empty() {
        let pool_size = external.len().min(MAX_EXTERNAL_JOBS);
        let resolved_ref = &resolved_values;
        let sources_ref = &sources;

        let (job_tx, job_rx) = mpsc::channel::<&String>();
        let (res_tx, res_rx) = mpsc::channel::<(String, Result<String, ResolveError>)>();
        let job_rx = Mutex::new(job_rx);

        let results: Vec<(String, Result<String, ResolveError>)> = std::thread::scope(|s| {
            for _ in 0..pool_size {
                let job_rx = &job_rx;
                let res_tx = res_tx.clone();
                s.spawn(move || {
                    loop {
                        // Short critical section: pull one job, release
                        // the lock, then do the (slow) subprocess work.
                        let next = job_rx.lock().expect("job queue mutex poisoned").recv();
                        let Ok(name) = next else { return };
                        let source = &sources_ref[name.as_str()];
                        let value = resolve_source(
                            source,
                            name,
                            environment,
                            tags,
                            overrides,
                            timestamp,
                            resolved_ref,
                        );
                        if res_tx.send((name.clone(), value)).is_err() {
                            return;
                        }
                    }
                });
            }
            for name in external.iter().copied() {
                job_tx.send(name).expect("workers still alive");
            }
            drop(job_tx);
            drop(res_tx);
            res_rx.into_iter().collect()
        });

        let mut errors: Vec<ResolveError> = Vec::new();
        for (name, result) in results {
            match result {
                Ok(value) => {
                    resolved_values.insert(name, value);
                }
                Err(e) => errors.push(e),
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
    } else {
        for name in &external {
            let source = &sources[name.as_str()];
            let value = resolve_source(
                source,
                name,
                environment,
                tags,
                overrides,
                timestamp,
                &resolved_values,
            )
            .map_err(|e| vec![e])?;
            resolved_values.insert((*name).clone(), value);
        }
    }

    // Resolve templates sequentially in topological order.
    for name in &templates {
        let source = &sources[name.as_str()];
        let value = resolve_source(
            source,
            name,
            environment,
            tags,
            overrides,
            timestamp,
            &resolved_values,
        )
        .map_err(|e| vec![e])?;
        resolved_values.insert((*name).clone(), value);
    }

    let mut results: Vec<Resolved> = order
        .iter()
        .map(|name| {
            let description = config.variables[name].description.clone();
            Resolved {
                name: name.clone(),
                value: resolved_values.remove(name.as_str()).unwrap(),
                description,
            }
        })
        .collect();
    results.sort_by(|a, b| a.name.cmp(&b.name));

    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Override;

    const TS: &str = "2025-01-01T00:00:00+00:00";

    fn resolve(
        config: &Config,
        environment: &str,
        tags: &[String],
        overrides: &[String],
    ) -> Result<Vec<Resolved>, Vec<ResolveError>> {
        resolve_all(config, environment, tags, overrides, TS, true)
    }

    fn literal(value: &str) -> Source {
        Source::Literal(value.to_owned())
    }

    fn template(value: &str) -> Source {
        Source::Template(value.to_owned())
    }

    fn cmd(args: Vec<&str>) -> Source {
        Source::Cmd(args.into_iter().map(ToOwned::to_owned).collect())
    }

    fn sh(script: &str) -> Source {
        Source::Sh(script.to_owned())
    }

    fn skip() -> Source {
        Source::Skip
    }

    fn var(envs: BTreeMap<String, Source>) -> crate::config::Variable {
        crate::config::Variable {
            description: None,
            tags: vec![],
            default: None,
            envs,
            overrides: BTreeMap::new(),
        }
    }

    fn var_with_default(
        default: Source,
        envs: BTreeMap<String, Source>,
    ) -> crate::config::Variable {
        crate::config::Variable {
            description: None,
            tags: vec![],
            default: Some(default),
            envs,
            overrides: BTreeMap::new(),
        }
    }

    fn var_tagged(tags: Vec<&str>, envs: BTreeMap<String, Source>) -> crate::config::Variable {
        crate::config::Variable {
            description: None,
            tags: tags.into_iter().map(ToOwned::to_owned).collect(),
            default: None,
            envs,
            overrides: BTreeMap::new(),
        }
    }

    #[test]
    fn test_template_references() {
        let refs =
            template_references("postgresql://{{ USER }}:{{ PASS }}@localhost/{{ DB }}").unwrap();
        assert_eq!(
            refs,
            HashSet::from(["USER".to_owned(), "PASS".to_owned(), "DB".to_owned()])
        );
    }

    #[test]
    fn test_template_references_empty() {
        let refs = template_references("no references here").unwrap();
        assert!(refs.is_empty());
    }

    #[test]
    fn test_resolve_literal() {
        let config = Config {
            variables: BTreeMap::from([("FOO".to_owned(), {
                let mut v = var(BTreeMap::from([("local".to_owned(), literal("bar"))]));
                v.description = Some("A foo".to_owned());
                v
            })]),
        };
        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].name, "FOO");
        assert_eq!(resolved[0].value, "bar");
    }

    #[test]
    fn test_resolve_template() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "USER".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), literal("alice"))])),
                ),
                (
                    "GREETING".to_owned(),
                    var(BTreeMap::from([(
                        "local".to_owned(),
                        template("hello {{ USER }}!"),
                    )])),
                ),
            ]),
        };
        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        let greeting = resolved.iter().find(|r| r.name == "GREETING").unwrap();
        assert_eq!(greeting.value, "hello alice!");
    }

    #[test]
    fn test_resolve_template_urlencode() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "USER".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), literal("alice"))])),
                ),
                (
                    "PASS".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), literal("p@ss:word"))])),
                ),
                (
                    "CONN".to_owned(),
                    var(BTreeMap::from([(
                        "local".to_owned(),
                        template("{{ USER | urlencode }}:{{ PASS | urlencode }}"),
                    )])),
                ),
            ]),
        };
        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        let conn = resolved.iter().find(|r| r.name == "CONN").unwrap();
        assert_eq!(conn.value, "alice:p%40ss%3Aword");
    }

    #[test]
    fn test_missing_environment() {
        let config = Config {
            variables: BTreeMap::from([(
                "FOO".to_owned(),
                var(BTreeMap::from([("prod".to_owned(), literal("x"))])),
            )]),
        };
        let err = resolve(&config, "local", &[], &[]).unwrap_err();
        assert_eq!(err.len(), 1);
        assert!(matches!(err[0].kind, ResolveErrorKind::NoConfig));
    }

    #[test]
    fn test_circular_dependency() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "A".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), template("{{ B }}"))])),
                ),
                (
                    "B".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), template("{{ A }}"))])),
                ),
            ]),
        };
        let err = resolve(&config, "local", &[], &[]).unwrap_err();
        assert!(err
            .iter()
            .any(|e| matches!(&e.kind, ResolveErrorKind::CircularDependency { chain } if chain.len() >= 3)));
    }

    #[test]
    fn test_unknown_reference() {
        let config = Config {
            variables: BTreeMap::from([(
                "A".to_owned(),
                var(BTreeMap::from([(
                    "local".to_owned(),
                    template("{{ NONEXISTENT }}"),
                )])),
            )]),
        };
        let err = resolve(&config, "local", &[], &[]).unwrap_err();
        assert!(err.iter().any(
            |e| matches!(&e.kind, ResolveErrorKind::UnknownReference { name } if name == "NONEXISTENT")
        ));
    }

    #[test]
    fn test_resolve_cmd_echo() {
        let config = Config {
            variables: BTreeMap::from([(
                "VAL".to_owned(),
                var(BTreeMap::from([(
                    "local".to_owned(),
                    cmd(vec!["echo", "hello"]),
                )])),
            )]),
        };
        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        assert_eq!(resolved[0].value, "hello");
    }

    #[test]
    fn test_default_fallback() {
        let config = Config {
            variables: BTreeMap::from([(
                "FOO".to_owned(),
                var_with_default(literal("fallback"), BTreeMap::new()),
            )]),
        };
        let resolved = resolve(&config, "any-env", &[], &[]).unwrap();
        assert_eq!(resolved[0].value, "fallback");
    }

    #[test]
    fn test_env_overrides_default() {
        let config = Config {
            variables: BTreeMap::from([(
                "FOO".to_owned(),
                var_with_default(
                    literal("fallback"),
                    BTreeMap::from([("local".to_owned(), literal("override"))]),
                ),
            )]),
        };
        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        assert_eq!(resolved[0].value, "override");
    }

    #[test]
    fn test_circular_dependency_chain_message() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "A".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), template("{{ B }}"))])),
                ),
                (
                    "B".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), template("{{ C }}"))])),
                ),
                (
                    "C".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), template("{{ A }}"))])),
                ),
            ]),
        };
        let err = resolve(&config, "local", &[], &[]).unwrap_err();
        let cycle = err
            .iter()
            .find_map(|e| match &e.kind {
                ResolveErrorKind::CircularDependency { chain } => Some(chain),
                _ => None,
            })
            .expect("should have a cycle error");
        // Chain should be e.g. ["A", "B", "C", "A"]
        assert_eq!(
            cycle.first(),
            cycle.last(),
            "chain should start and end with same node"
        );
        assert_eq!(
            cycle.len(),
            4,
            "3-node cycle should have 4 entries (A->B->C->A)"
        );
    }

    #[test]
    fn test_skip_omits_variable() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "KEEP".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), literal("yes"))])),
                ),
                (
                    "DROP".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), skip())])),
                ),
            ]),
        };
        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].name, "KEEP");
    }

    #[test]
    fn test_skip_as_default() {
        let config = Config {
            variables: BTreeMap::from([(
                "VAR".to_owned(),
                var_with_default(
                    skip(),
                    BTreeMap::from([("staging".to_owned(), literal("yes"))]),
                ),
            )]),
        };
        // In staging, the env override provides a value.
        let resolved = resolve(&config, "staging", &[], &[]).unwrap();
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].value, "yes");
        // In prod, the default skip applies — variable is omitted.
        let resolved = resolve(&config, "prod", &[], &[]).unwrap();
        assert!(resolved.is_empty());
    }

    #[test]
    fn test_skip_reference_errors() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "SKIPPED".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), skip())])),
                ),
                (
                    "USER".to_owned(),
                    var(BTreeMap::from([(
                        "local".to_owned(),
                        template("hi {{ SKIPPED }}"),
                    )])),
                ),
            ]),
        };
        let err = resolve(&config, "local", &[], &[]).unwrap_err();
        assert!(err.iter().any(
            |e| matches!(&e.kind, ResolveErrorKind::UnknownReference { name } if name == "SKIPPED")
        ));
    }

    #[test]
    fn test_resolve_sh() {
        let config = Config {
            variables: BTreeMap::from([(
                "VAL".to_owned(),
                var(BTreeMap::from([("local".to_owned(), sh("echo hello"))])),
            )]),
        };
        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        assert_eq!(resolved[0].value, "hello");
    }

    // --- Tag filtering tests ---

    #[test]
    fn test_no_cli_tags_excludes_tagged() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "UNTAGGED".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), literal("a"))])),
                ),
                (
                    "TAGGED".to_owned(),
                    var_tagged(
                        vec!["vault"],
                        BTreeMap::from([("local".to_owned(), literal("b"))]),
                    ),
                ),
            ]),
        };
        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].name, "UNTAGGED");
    }

    #[test]
    fn test_cli_tags_match_includes_variable() {
        let config = Config {
            variables: BTreeMap::from([(
                "SECRET".to_owned(),
                var_tagged(
                    vec!["vault"],
                    BTreeMap::from([("local".to_owned(), literal("s3cret"))]),
                ),
            )]),
        };
        let resolved = resolve(&config, "local", &["vault".to_owned()], &[]).unwrap();
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].value, "s3cret");
    }

    #[test]
    fn test_cli_tags_no_match_excludes_variable() {
        let config = Config {
            variables: BTreeMap::from([(
                "SECRET".to_owned(),
                var_tagged(
                    vec!["vault"],
                    BTreeMap::from([("local".to_owned(), literal("s3cret"))]),
                ),
            )]),
        };
        let resolved = resolve(&config, "local", &["oauth".to_owned()], &[]).unwrap();
        assert!(resolved.is_empty());
    }

    #[test]
    fn test_untagged_always_included_with_cli_tags() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "ALWAYS".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), literal("yes"))])),
                ),
                (
                    "CONDITIONAL".to_owned(),
                    var_tagged(
                        vec!["vault"],
                        BTreeMap::from([("local".to_owned(), literal("maybe"))]),
                    ),
                ),
            ]),
        };
        let resolved = resolve(&config, "local", &["other".to_owned()], &[]).unwrap();
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].name, "ALWAYS");
    }

    #[test]
    fn test_or_semantics_one_tag_matches() {
        let config = Config {
            variables: BTreeMap::from([(
                "MULTI".to_owned(),
                var_tagged(
                    vec!["a", "b", "c"],
                    BTreeMap::from([("local".to_owned(), literal("val"))]),
                ),
            )]),
        };
        let resolved = resolve(&config, "local", &["b".to_owned()], &[]).unwrap();
        assert_eq!(resolved.len(), 1);
    }

    #[test]
    fn test_multiple_cli_tags() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "VAULT_VAR".to_owned(),
                    var_tagged(
                        vec!["vault"],
                        BTreeMap::from([("local".to_owned(), literal("v"))]),
                    ),
                ),
                (
                    "OAUTH_VAR".to_owned(),
                    var_tagged(
                        vec!["oauth"],
                        BTreeMap::from([("local".to_owned(), literal("o"))]),
                    ),
                ),
                (
                    "OTHER_VAR".to_owned(),
                    var_tagged(
                        vec!["other"],
                        BTreeMap::from([("local".to_owned(), literal("x"))]),
                    ),
                ),
            ]),
        };
        let resolved = resolve(
            &config,
            "local",
            &["vault".to_owned(), "oauth".to_owned()],
            &[],
        )
        .unwrap();
        assert_eq!(resolved.len(), 2);
        let names: Vec<&str> = resolved.iter().map(|r| r.name.as_str()).collect();
        assert!(names.contains(&"VAULT_VAR"));
        assert!(names.contains(&"OAUTH_VAR"));
    }

    #[test]
    fn test_excluded_variable_in_template_causes_error() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "SECRET".to_owned(),
                    var_tagged(
                        vec!["vault"],
                        BTreeMap::from([("local".to_owned(), literal("s3cret"))]),
                    ),
                ),
                (
                    "CONN".to_owned(),
                    var(BTreeMap::from([(
                        "local".to_owned(),
                        template("dsn://{{ SECRET }}@host"),
                    )])),
                ),
            ]),
        };
        // SECRET is excluded by tag filter (no matching tag), so CONN's
        // template reference fails
        let err = resolve(&config, "local", &[], &[]).unwrap_err();
        assert!(err.iter().any(
            |e| matches!(&e.kind, ResolveErrorKind::UnknownReference { name } if name == "SECRET")
        ));
    }

    #[test]
    fn test_empty_tags_behaves_as_untagged() {
        let config = Config {
            variables: BTreeMap::from([(
                "VAR".to_owned(),
                crate::config::Variable {
                    description: None,
                    tags: vec![],
                    default: None,
                    envs: BTreeMap::from([("local".to_owned(), literal("val"))]),
                    overrides: BTreeMap::new(),
                },
            )]),
        };
        let resolved = resolve(&config, "local", &["something".to_owned()], &[]).unwrap();
        assert_eq!(resolved.len(), 1);
    }

    #[test]
    fn test_tag_filtering_and_skip_are_orthogonal() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "TAGGED_SKIP".to_owned(),
                    var_tagged(
                        vec!["vault"],
                        BTreeMap::from([("local".to_owned(), skip())]),
                    ),
                ),
                (
                    "TAGGED_KEEP".to_owned(),
                    var_tagged(
                        vec!["vault"],
                        BTreeMap::from([("local".to_owned(), literal("kept"))]),
                    ),
                ),
            ]),
        };
        let resolved = resolve(&config, "local", &["vault".to_owned()], &[]).unwrap();
        // TAGGED_SKIP is included by tag but skipped by source
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].name, "TAGGED_KEEP");
    }

    #[test]
    fn test_tag_excluded_variable_no_config_no_error() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "ALWAYS".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), literal("yes"))])),
                ),
                (
                    "PROD_ONLY".to_owned(),
                    var_tagged(
                        vec!["prod-secrets"],
                        // No config for "local" environment, and no default
                        BTreeMap::from([("prod".to_owned(), literal("secret"))]),
                    ),
                ),
            ]),
        };
        // PROD_ONLY is tagged, so without --tag prod-secrets it's excluded,
        // avoiding the NoConfig error it would otherwise produce for "local".
        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].name, "ALWAYS");
    }

    // --- Override tests ---

    fn var_with_overrides(
        default: Option<Source>,
        envs: BTreeMap<String, Source>,
        overrides: BTreeMap<String, Override>,
    ) -> crate::config::Variable {
        crate::config::Variable {
            description: None,
            tags: vec![],
            default,
            envs,
            overrides,
        }
    }

    #[test]
    fn test_override_env_specific() {
        let config = Config {
            variables: BTreeMap::from([(
                "DB_HOST".to_owned(),
                var_with_overrides(
                    Some(literal("localhost")),
                    BTreeMap::from([("prod".to_owned(), literal("172.10.0.1"))]),
                    BTreeMap::from([(
                        "read-replica".to_owned(),
                        Override {
                            default: None,
                            envs: BTreeMap::from([("prod".to_owned(), literal("172.10.0.2"))]),
                        },
                    )]),
                ),
            )]),
        };
        let resolved = resolve(&config, "prod", &[], &["read-replica".to_owned()]).unwrap();
        assert_eq!(resolved[0].value, "172.10.0.2");
    }

    #[test]
    fn test_override_default() {
        let config = Config {
            variables: BTreeMap::from([(
                "DB_HOST".to_owned(),
                var_with_overrides(
                    Some(literal("localhost")),
                    BTreeMap::new(),
                    BTreeMap::from([(
                        "read-replica".to_owned(),
                        Override {
                            default: Some(literal("localhost-ro")),
                            envs: BTreeMap::new(),
                        },
                    )]),
                ),
            )]),
        };
        let resolved = resolve(&config, "any-env", &[], &["read-replica".to_owned()]).unwrap();
        assert_eq!(resolved[0].value, "localhost-ro");
    }

    #[test]
    fn test_override_fallback_to_base_env() {
        // Override is defined but has no entry for this env, falls to base env.
        let config = Config {
            variables: BTreeMap::from([(
                "DB_HOST".to_owned(),
                var_with_overrides(
                    Some(literal("localhost")),
                    BTreeMap::from([("staging".to_owned(), literal("staging-host"))]),
                    BTreeMap::from([(
                        "read-replica".to_owned(),
                        Override {
                            default: None,
                            envs: BTreeMap::from([("prod".to_owned(), literal("prod-ro"))]),
                        },
                    )]),
                ),
            )]),
        };
        let resolved = resolve(&config, "staging", &[], &["read-replica".to_owned()]).unwrap();
        assert_eq!(resolved[0].value, "staging-host");
    }

    #[test]
    fn test_override_fallback_to_base_default() {
        // Override defined but no source at any level except base default.
        let config = Config {
            variables: BTreeMap::from([(
                "DB_HOST".to_owned(),
                var_with_overrides(
                    Some(literal("fallback")),
                    BTreeMap::new(),
                    BTreeMap::from([(
                        "read-replica".to_owned(),
                        Override {
                            default: None,
                            envs: BTreeMap::from([("prod".to_owned(), literal("prod-ro"))]),
                        },
                    )]),
                ),
            )]),
        };
        let resolved = resolve(&config, "staging", &[], &["read-replica".to_owned()]).unwrap();
        assert_eq!(resolved[0].value, "fallback");
    }

    #[test]
    fn test_override_full_chain() {
        // Verify all four fallback levels with a single variable.
        let config = Config {
            variables: BTreeMap::from([(
                "VAR".to_owned(),
                var_with_overrides(
                    Some(literal("base-default")),
                    BTreeMap::from([("prod".to_owned(), literal("base-prod"))]),
                    BTreeMap::from([(
                        "alt".to_owned(),
                        Override {
                            default: Some(literal("ovr-default")),
                            envs: BTreeMap::from([("prod".to_owned(), literal("ovr-prod"))]),
                        },
                    )]),
                ),
            )]),
        };

        // Level 1: override env
        let r = resolve(&config, "prod", &[], &["alt".to_owned()]).unwrap();
        assert_eq!(r[0].value, "ovr-prod");

        // Level 2: override default (env not in override)
        let r = resolve(&config, "staging", &[], &["alt".to_owned()]).unwrap();
        assert_eq!(r[0].value, "ovr-default");

        // Without override active, base env
        let r = resolve(&config, "prod", &[], &[]).unwrap();
        assert_eq!(r[0].value, "base-prod");

        // Without override active, base default
        let r = resolve(&config, "staging", &[], &[]).unwrap();
        assert_eq!(r[0].value, "base-default");
    }

    #[test]
    fn test_no_override_ignores_data() {
        let config = Config {
            variables: BTreeMap::from([(
                "DB_HOST".to_owned(),
                var_with_overrides(
                    Some(literal("base")),
                    BTreeMap::new(),
                    BTreeMap::from([(
                        "read-replica".to_owned(),
                        Override {
                            default: Some(literal("override-val")),
                            envs: BTreeMap::new(),
                        },
                    )]),
                ),
            )]),
        };
        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        assert_eq!(resolved[0].value, "base");
    }

    #[test]
    fn test_override_with_skip() {
        let config = Config {
            variables: BTreeMap::from([(
                "VAR".to_owned(),
                var_with_overrides(
                    Some(literal("present")),
                    BTreeMap::new(),
                    BTreeMap::from([(
                        "disable".to_owned(),
                        Override {
                            default: Some(skip()),
                            envs: BTreeMap::new(),
                        },
                    )]),
                ),
            )]),
        };
        let resolved = resolve(&config, "local", &[], &["disable".to_owned()]).unwrap();
        assert!(resolved.is_empty());
    }

    #[test]
    fn test_override_with_template() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "HOST".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), literal("db.local"))])),
                ),
                (
                    "CONN".to_owned(),
                    var_with_overrides(
                        Some(template("postgres://{{ HOST }}/main")),
                        BTreeMap::new(),
                        BTreeMap::from([(
                            "alt".to_owned(),
                            Override {
                                default: Some(template("postgres://{{ HOST }}/replica")),
                                envs: BTreeMap::new(),
                            },
                        )]),
                    ),
                ),
            ]),
        };
        let resolved = resolve(&config, "local", &[], &["alt".to_owned()]).unwrap();
        let conn = resolved.iter().find(|r| r.name == "CONN").unwrap();
        assert_eq!(conn.value, "postgres://db.local/replica");
    }

    #[test]
    fn test_override_with_tags() {
        // Tags and overrides are orthogonal.
        let config = Config {
            variables: BTreeMap::from([
                (
                    "TAGGED".to_owned(),
                    crate::config::Variable {
                        description: None,
                        tags: vec!["vault".to_owned()],
                        default: Some(literal("base")),
                        envs: BTreeMap::new(),
                        overrides: BTreeMap::from([(
                            "alt".to_owned(),
                            Override {
                                default: Some(literal("alt-val")),
                                envs: BTreeMap::new(),
                            },
                        )]),
                    },
                ),
                (
                    "ALWAYS".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), literal("yes"))])),
                ),
            ]),
        };
        // Tag not matched: TAGGED excluded, override irrelevant.
        let resolved = resolve(&config, "local", &[], &["alt".to_owned()]).unwrap();
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].name, "ALWAYS");

        // Tag matched and override active: override value used.
        let resolved =
            resolve(&config, "local", &["vault".to_owned()], &["alt".to_owned()]).unwrap();
        let tagged = resolved.iter().find(|r| r.name == "TAGGED").unwrap();
        assert_eq!(tagged.value, "alt-val");
    }

    #[test]
    fn test_override_no_config_error() {
        // No source at any level → NoConfig.
        let config = Config {
            variables: BTreeMap::from([(
                "VAR".to_owned(),
                var_with_overrides(
                    None,
                    BTreeMap::new(),
                    BTreeMap::from([(
                        "alt".to_owned(),
                        Override {
                            default: None,
                            envs: BTreeMap::new(),
                        },
                    )]),
                ),
            )]),
        };
        let err = resolve(&config, "local", &[], &["alt".to_owned()]).unwrap_err();
        assert!(
            err.iter()
                .any(|e| matches!(e.kind, ResolveErrorKind::NoConfig))
        );
    }

    #[test]
    fn test_override_undefined_for_variable() {
        // Requested override not defined on this variable, falls to base.
        let config = Config {
            variables: BTreeMap::from([(
                "VAR".to_owned(),
                var_with_default(literal("base"), BTreeMap::new()),
            )]),
        };
        let resolved = resolve(&config, "any", &[], &["nonexistent".to_owned()]).unwrap();
        assert_eq!(resolved[0].value, "base");
    }

    #[test]
    fn test_multiple_overrides_disjoint() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "DB_HOST".to_owned(),
                    var_with_overrides(
                        Some(literal("main-db")),
                        BTreeMap::new(),
                        BTreeMap::from([(
                            "read-replica".to_owned(),
                            Override {
                                default: Some(literal("replica-db")),
                                envs: BTreeMap::new(),
                            },
                        )]),
                    ),
                ),
                (
                    "CACHE".to_owned(),
                    var_with_overrides(
                        Some(literal("lru")),
                        BTreeMap::new(),
                        BTreeMap::from([(
                            "aggressive".to_owned(),
                            Override {
                                default: Some(literal("lfu")),
                                envs: BTreeMap::new(),
                            },
                        )]),
                    ),
                ),
            ]),
        };
        let resolved = resolve(
            &config,
            "prod",
            &[],
            &["read-replica".to_owned(), "aggressive".to_owned()],
        )
        .unwrap();
        let db = resolved.iter().find(|r| r.name == "DB_HOST").unwrap();
        assert_eq!(db.value, "replica-db");
        let cache = resolved.iter().find(|r| r.name == "CACHE").unwrap();
        assert_eq!(cache.value, "lfu");
    }

    #[test]
    fn test_resolve_template_shell_escape() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "PASS".to_owned(),
                    var(BTreeMap::from([(
                        "local".to_owned(),
                        literal("it's a secret"),
                    )])),
                ),
                (
                    "ESCAPED".to_owned(),
                    var(BTreeMap::from([(
                        "local".to_owned(),
                        template("{{ PASS | shell_escape }}"),
                    )])),
                ),
            ]),
        };
        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        let escaped = resolved.iter().find(|r| r.name == "ESCAPED").unwrap();
        assert_eq!(escaped.value, "it'\\''s a secret");
    }

    #[test]
    fn test_resolve_template_builtin_filter() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "NAME".to_owned(),
                    var(BTreeMap::from([("local".to_owned(), literal("hello"))])),
                ),
                (
                    "UPPER".to_owned(),
                    var(BTreeMap::from([(
                        "local".to_owned(),
                        template("{{ NAME | upper }}"),
                    )])),
                ),
            ]),
        };
        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        let upper = resolved.iter().find(|r| r.name == "UPPER").unwrap();
        assert_eq!(upper.value, "HELLO");
    }

    #[test]
    fn test_multiple_overrides_conflict() {
        let config = Config {
            variables: BTreeMap::from([(
                "VAR".to_owned(),
                var_with_overrides(
                    Some(literal("base")),
                    BTreeMap::new(),
                    BTreeMap::from([
                        (
                            "a".to_owned(),
                            Override {
                                default: Some(literal("a-val")),
                                envs: BTreeMap::new(),
                            },
                        ),
                        (
                            "b".to_owned(),
                            Override {
                                default: Some(literal("b-val")),
                                envs: BTreeMap::new(),
                            },
                        ),
                    ]),
                ),
            )]),
        };
        let err = resolve(&config, "prod", &[], &["a".to_owned(), "b".to_owned()]).unwrap_err();
        assert!(err.iter().any(|e| matches!(
            &e.kind,
            ResolveErrorKind::ConflictingOverrides { names }
            if names.len() == 2
        )));
    }

    // --- Meta object tests ---

    #[test]
    fn test_template_meta_environment() {
        let config = Config {
            variables: BTreeMap::from([(
                "URL".to_owned(),
                var(BTreeMap::from([(
                    "staging".to_owned(),
                    template("https://{{ meta.environment }}.example.com"),
                )])),
            )]),
        };
        let resolved = resolve(&config, "staging", &[], &[]).unwrap();
        assert_eq!(resolved[0].value, "https://staging.example.com");
    }

    #[test]
    fn test_template_meta_with_variable_refs() {
        let config = Config {
            variables: BTreeMap::from([
                (
                    "HOST".to_owned(),
                    var(BTreeMap::from([("prod".to_owned(), literal("db.prod"))])),
                ),
                (
                    "CONN".to_owned(),
                    var(BTreeMap::from([(
                        "prod".to_owned(),
                        template("postgres://{{ HOST }}/{{ meta.environment }}"),
                    )])),
                ),
            ]),
        };
        let resolved = resolve(&config, "prod", &[], &[]).unwrap();
        let conn = resolved.iter().find(|r| r.name == "CONN").unwrap();
        assert_eq!(conn.value, "postgres://db.prod/prod");
    }

    #[test]
    fn test_template_meta_tags() {
        let config = Config {
            variables: BTreeMap::from([(
                "TAGS".to_owned(),
                var_with_default(template("{{ meta.tags | join(\",\") }}"), BTreeMap::new()),
            )]),
        };
        let resolved = resolve(
            &config,
            "local",
            &["vault".to_owned(), "oauth".to_owned()],
            &[],
        )
        .unwrap();
        assert_eq!(resolved[0].value, "vault,oauth");
    }

    #[test]
    fn test_sh_sees_envoke_metadata() {
        let config = Config {
            variables: BTreeMap::from([(
                "META".to_owned(),
                var_with_default(
                    sh("echo \"$ENVOKE_ENV|$ENVOKE_TAGS|$ENVOKE_OVERRIDES\""),
                    BTreeMap::new(),
                ),
            )]),
        };
        let resolved = resolve(
            &config,
            "staging",
            &["vault".to_owned(), "oauth".to_owned()],
            &["fast".to_owned()],
        )
        .unwrap();
        assert_eq!(resolved[0].value, "staging|vault,oauth|fast");

        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        assert_eq!(resolved[0].value, "local||");
    }

    #[test]
    fn test_cmd_sees_envoke_env() {
        let config = Config {
            variables: BTreeMap::from([(
                "ENV".to_owned(),
                var_with_default(cmd(vec!["printenv", "ENVOKE_ENV"]), BTreeMap::new()),
            )]),
        };
        let resolved = resolve(&config, "prod", &[], &[]).unwrap();
        assert_eq!(resolved[0].value, "prod");
    }

    #[test]
    fn test_template_meta_tags_tojson() {
        let config = Config {
            variables: BTreeMap::from([(
                "TAGS".to_owned(),
                var_with_default(template("{{ meta.tags | tojson }}"), BTreeMap::new()),
            )]),
        };
        let resolved = resolve(
            &config,
            "local",
            &["vault".to_owned(), "oauth".to_owned()],
            &[],
        )
        .unwrap();
        let tags: Vec<String> = serde_json::from_str(&resolved[0].value).unwrap();
        assert_eq!(tags, ["vault", "oauth"]);
    }

    #[test]
    fn test_template_meta_overrides() {
        let config = Config {
            variables: BTreeMap::from([(
                "OVERRIDES".to_owned(),
                var_with_default(
                    template("{{ meta.overrides | join(\",\") }}"),
                    BTreeMap::new(),
                ),
            )]),
        };
        let resolved = resolve(
            &config,
            "local",
            &[],
            &["alt".to_owned(), "fast".to_owned()],
        )
        .unwrap();
        assert_eq!(resolved[0].value, "alt,fast");
    }

    #[test]
    fn test_template_meta_timestamp() {
        let config = Config {
            variables: BTreeMap::from([(
                "TS".to_owned(),
                var_with_default(template("{{ meta.timestamp }}"), BTreeMap::new()),
            )]),
        };
        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        assert_eq!(resolved[0].value, TS);
    }

    fn cmd_saturation_config(count: usize) -> (Config, Vec<(String, String)>) {
        assert!(count > MAX_EXTERNAL_JOBS, "fixture must exceed pool size");
        let mut variables = BTreeMap::new();
        let mut expected = Vec::with_capacity(count);
        for i in 0..count {
            let name = format!("VAR_{i:02}");
            let value = format!("value-{i}");
            variables.insert(
                name.clone(),
                var(BTreeMap::from([(
                    "local".to_owned(),
                    cmd(vec!["echo", &value]),
                )])),
            );
            expected.push((name, value));
        }
        (Config { variables }, expected)
    }

    #[test]
    fn test_parallel_queue_saturation() {
        let (config, expected) = cmd_saturation_config(MAX_EXTERNAL_JOBS * 3);
        let resolved = resolve(&config, "local", &[], &[]).unwrap();
        let got: Vec<(String, String)> = resolved.into_iter().map(|r| (r.name, r.value)).collect();
        assert_eq!(got, expected);
    }

    #[test]
    fn test_parallel_mixed_success_and_error() {
        let mut variables = BTreeMap::new();
        for name in ["OK_A", "OK_B", "OK_C"] {
            variables.insert(
                name.to_owned(),
                var(BTreeMap::from([(
                    "local".to_owned(),
                    cmd(vec!["echo", "ok"]),
                )])),
            );
        }
        for name in ["FAIL_X", "FAIL_Y"] {
            variables.insert(
                name.to_owned(),
                var(BTreeMap::from([("local".to_owned(), cmd(vec!["false"]))])),
            );
        }
        let config = Config { variables };
        let errors = resolve(&config, "local", &[], &[]).unwrap_err();
        let mut failing: Vec<String> = errors.into_iter().map(|e| e.variable).collect();
        failing.sort();
        assert_eq!(failing, vec!["FAIL_X".to_owned(), "FAIL_Y".to_owned()]);
    }

    #[test]
    fn test_sequential_resolves_same_values_as_parallel() {
        let (config, expected) = cmd_saturation_config(MAX_EXTERNAL_JOBS * 3);
        let resolved = resolve_all(&config, "local", &[], &[], TS, false).unwrap();
        let got: Vec<(String, String)> = resolved.into_iter().map(|r| (r.name, r.value)).collect();
        assert_eq!(got, expected);
    }
}

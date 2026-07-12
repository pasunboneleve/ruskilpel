use crate::types::{EvalCase, Params, RunWarning, Skill};
use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Deserialize)]
struct EvalsFile {
    evals: Vec<RawEval>,
}

#[derive(Debug, Deserialize)]
struct RawEval {
    id: Option<Value>,
    name: Option<String>,
    prompt: String,
    expected_output: Option<String>,
    files: Option<Vec<PathBuf>>,
    assertions: Option<Vec<RawAssertion>>,
    params: Option<Params>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawAssertion {
    Text(String),
    Object {
        text: Option<String>,
        value: Option<String>,
        criterion: Option<String>,
    },
}

#[derive(Debug, Deserialize)]
struct Frontmatter {
    name: Option<String>,
    description: Option<String>,
}

pub fn discover_skills(
    root: &Path,
    relpaths: &[String],
    eval_ids: &[String],
) -> Result<(Vec<Skill>, Vec<RunWarning>)> {
    if relpaths.is_empty() {
        discover_all(root, eval_ids)
    } else {
        discover_selected(root, relpaths, eval_ids)
    }
}

fn discover_selected(
    root: &Path,
    relpaths: &[String],
    eval_ids: &[String],
) -> Result<(Vec<Skill>, Vec<RunWarning>)> {
    let require_eval_ids = relpaths.len() == 1;
    let mut skills = Vec::new();
    let mut warnings = Vec::new();
    for rel in relpaths {
        match load_skill(root, Path::new(rel), eval_ids, require_eval_ids) {
            Ok(skill) if !skill.evals.is_empty() => skills.push(skill),
            Ok(_) => {}
            Err(err) if is_missing_evals(&err) => warnings.push(RunWarning {
                skill: rel.clone(),
                message: "no evals file found; skipping skill".to_string(),
            }),
            Err(err) => return Err(err),
        }
    }
    if skills.is_empty() {
        bail!(
            "no selected skills with evals found under {}",
            root.display()
        );
    }
    Ok((skills, warnings))
}

fn discover_all(root: &Path, eval_ids: &[String]) -> Result<(Vec<Skill>, Vec<RunWarning>)> {
    let mut rels = skill_dirs(root)?;
    rels.sort();
    let mut skills = Vec::new();
    let mut warnings = Vec::new();
    for rel in rels {
        match load_skill(root, &rel, eval_ids, false) {
            Ok(skill) if !skill.evals.is_empty() => skills.push(skill),
            Ok(_) => {}
            Err(err) if is_missing_evals(&err) => warnings.push(RunWarning {
                skill: rel.display().to_string(),
                message: "no evals file found; skipping skill".to_string(),
            }),
            Err(err) => return Err(err),
        }
    }
    if skills.is_empty() {
        bail!("no skills with evals found under {}", root.display());
    }
    Ok((skills, warnings))
}

fn skill_dirs(root: &Path) -> Result<Vec<PathBuf>> {
    let mut dirs = Vec::new();
    for entry in WalkDir::new(root).follow_links(false).into_iter() {
        let entry = entry.with_context(|| format!("walk {}", root.display()))?;
        if !entry.file_type().is_dir() {
            continue;
        }
        let path = entry.path();
        if path.join("SKILL.md").is_file() {
            let rel = path.strip_prefix(root).unwrap_or(path);
            if !rel.as_os_str().is_empty() {
                dirs.push(rel.to_path_buf());
            }
        }
    }
    Ok(dirs)
}

fn load_skill(
    root: &Path,
    rel: &Path,
    eval_ids: &[String],
    require_eval_ids: bool,
) -> Result<Skill> {
    let dir = root.join(rel);
    let skill_md = std::fs::read_to_string(dir.join("SKILL.md"))
        .with_context(|| format!("read {}", dir.join("SKILL.md").display()))?;
    let (front_name, description, body) = parse_skill_markdown(&skill_md);
    let name = if front_name.is_empty() {
        dir.file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("skill")
            .to_string()
    } else {
        front_name
    };
    let eval_file = find_evals_file(&dir)
        .ok_or_else(|| anyhow!("evals file not found for {}", rel.display()))?;
    let evals = read_evals(&eval_file)?;
    let filtered = filter_eval_ids(eval_ids, rel, require_eval_ids, evals)?;
    Ok(Skill {
        name,
        rel_path: rel.to_path_buf(),
        dir,
        description,
        body,
        evals: filtered,
    })
}

fn find_evals_file(dir: &Path) -> Option<PathBuf> {
    [
        dir.join("evals/evals.yaml"),
        dir.join("evals/evals.yml"),
        dir.join("evals/evals.json"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

fn read_evals(path: &Path) -> Result<Vec<EvalCase>> {
    let bytes = std::fs::read(path).with_context(|| format!("read evals {}", path.display()))?;
    let file: EvalsFile = match path.extension().and_then(|value| value.to_str()) {
        Some("json") => serde_json::from_slice(&bytes).context("parse JSON evals")?,
        _ => serde_yaml::from_slice(&bytes).context("parse YAML evals")?,
    };
    if file.evals.is_empty() {
        bail!("evals array is empty");
    }
    file.evals.into_iter().map(parse_eval).collect()
}

fn parse_eval(raw: RawEval) -> Result<EvalCase> {
    let assertions = raw
        .assertions
        .unwrap_or_default()
        .into_iter()
        .map(parse_assertion)
        .collect::<Result<Vec<_>>>()?;
    let expected_output = raw.expected_output.unwrap_or_default();
    let final_assertions = if assertions.is_empty() && !expected_output.is_empty() {
        vec![expected_output.clone()]
    } else {
        assertions
    };
    if final_assertions.is_empty() {
        bail!("eval needs assertions or expected_output");
    }
    Ok(EvalCase {
        id: raw.id.map(stringify_id).unwrap_or_default(),
        name: raw.name.unwrap_or_default(),
        prompt: raw.prompt,
        expected_output,
        files: raw.files.unwrap_or_default(),
        assertions: final_assertions,
        params: raw.params.unwrap_or_default(),
    })
}

fn parse_assertion(raw: RawAssertion) -> Result<String> {
    match raw {
        RawAssertion::Text(text) => Ok(text),
        RawAssertion::Object {
            text,
            value,
            criterion,
        } => text
            .or(value)
            .or(criterion)
            .ok_or_else(|| anyhow!("assertion object needs text, value, or criterion")),
    }
}

fn filter_eval_ids(
    ids: &[String],
    rel: &Path,
    require_all: bool,
    evals: Vec<EvalCase>,
) -> Result<Vec<EvalCase>> {
    if ids.is_empty() {
        return Ok(evals);
    }
    let filtered = evals
        .into_iter()
        .filter(|eval| ids.iter().any(|id| id == &eval.id))
        .collect::<Vec<_>>();
    let missing = ids
        .iter()
        .filter(|id| !filtered.iter().any(|eval| &eval.id == *id))
        .cloned()
        .collect::<Vec<_>>();
    if require_all && !missing.is_empty() {
        bail!(
            "missing eval ids for {}: {}",
            rel.display(),
            missing.join(", ")
        );
    }
    Ok(filtered)
}

fn parse_skill_markdown(markdown: &str) -> (String, String, String) {
    let normalized = markdown
        .strip_prefix("---\r\n")
        .or_else(|| markdown.strip_prefix("---\n"));
    let Some(rest) = normalized else {
        return (String::new(), String::new(), markdown.trim().to_string());
    };
    let Some(end) = rest.find("\n---") else {
        return (String::new(), String::new(), markdown.trim().to_string());
    };
    let front = &rest[..end];
    let body = rest[end + 4..]
        .trim_matches(['\n', '\r'])
        .trim()
        .to_string();
    match serde_yaml::from_str::<Frontmatter>(front) {
        Ok(parsed) => (
            parsed.name.unwrap_or_default(),
            parsed.description.unwrap_or_default(),
            body,
        ),
        Err(_) => (field(front, "name"), field(front, "description"), body),
    }
}

fn field(front: &str, key: &str) -> String {
    front
        .lines()
        .find_map(|line| {
            line.strip_prefix(&format!("{key}:"))
                .map(|value| value.trim().trim_matches(['"', '\'']).to_string())
        })
        .unwrap_or_default()
}

fn stringify_id(value: Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text,
        Value::Number(number) => number.to_string(),
        Value::Bool(value) => value.to_string(),
        other => other.to_string(),
    }
}

fn is_missing_evals(err: &anyhow::Error) -> bool {
    let message = err.to_string();
    message.contains("evals file not found") || message.contains("find evals for")
}

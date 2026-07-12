use crate::slug::slugify;
use crate::types::{Mode, ModeRun, RunResult, Skill, SkillSummary, Summary};
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub fn write_json_file(path: &Path, value: &Value) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    let mut bytes = serde_json::to_vec(value).context("encode artifact JSON")?;
    bytes.push(b'\n');
    std::fs::write(path, bytes).with_context(|| format!("write {}", path.display()))
}

pub fn write_mode_artifacts(
    workspace: &Path,
    skill: &Skill,
    eval_slug: &str,
    mode: Mode,
    mode_run: &ModeRun,
) -> Result<PathBuf> {
    let dir = workspace
        .join(slugify(
            &skill.rel_path.display().to_string(),
            &slugify(&skill.name, "skill"),
        ))
        .join(eval_slug)
        .join(mode.as_str());
    write_json_file(
        &dir.join("output.json"),
        &json!({"output": mode_run.output}),
    )?;
    write_json_file(
        &dir.join("timing.json"),
        &serde_json::to_value(&mode_run.timing)?,
    )?;
    write_json_file(
        &dir.join("grading.json"),
        &serde_json::to_value(&mode_run.grading)?,
    )?;
    write_json_file(
        &dir.join("prompt.json"),
        &serde_json::to_value(&mode_run.prompt)?,
    )?;
    Ok(dir)
}

pub fn benchmark_path(workspace: &Path, skill: &Skill) -> PathBuf {
    workspace
        .join(slugify(
            &skill.rel_path.display().to_string(),
            &slugify(&skill.name, "skill"),
        ))
        .join("benchmark.json")
}

pub fn summary_json(summary: &Summary) -> Result<Value> {
    Ok(serde_json::to_value(summary)?)
}

pub fn skill_summary_json(summary: &SkillSummary) -> Result<Value> {
    Ok(serde_json::to_value(summary)?)
}

pub fn mode_run_json(mode_run: &ModeRun) -> Result<Value> {
    Ok(json!({
        "output": mode_run.output,
        "timing": mode_run.timing,
        "grading": mode_run.grading,
        "artifact": mode_run.artifact,
        "prompt": mode_run.prompt,
    }))
}

pub fn run_result_json(result: &RunResult) -> Result<Value> {
    let mut modes = serde_json::Map::new();
    for (mode, mode_run) in &result.mode_results {
        modes.insert(mode.as_str().to_string(), mode_run_json(mode_run)?);
    }
    Ok(json!({
        "skill": result.skill,
        "skill_path": result.skill_path,
        "eval_id": result.eval_id,
        "eval_name": result.eval_name,
        "eval_slug": result.eval_slug,
        "modes": Value::Object(modes),
    }))
}

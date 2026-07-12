use crate::types::{Config, Params};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ConfigFile {
    root: Option<PathBuf>,
    workspace: Option<PathBuf>,
    baseline: Option<bool>,
    provider: Option<String>,
    target: Option<String>,
    judge: Option<String>,
    #[serde(alias = "base_url")]
    base_url: Option<String>,
    #[serde(alias = "api_key_env")]
    api_key_env: Option<String>,
    skills: Option<Vec<String>>,
    #[serde(alias = "eval_ids")]
    eval_ids: Option<Vec<String>>,
    #[serde(alias = "min_pass")]
    min_pass: Option<f64>,
    #[serde(alias = "min_delta")]
    min_delta: Option<f64>,
    #[serde(alias = "target_params")]
    target_params: Option<Params>,
    #[serde(alias = "judge_params")]
    judge_params: Option<Params>,
    #[serde(alias = "log_format")]
    log_format: Option<String>,
    #[serde(alias = "log_file")]
    log_file: Option<PathBuf>,
    output: Option<String>,
}

pub fn load_config(path: &Path) -> Result<Config> {
    if path.as_os_str().is_empty() {
        return Ok(Config::default());
    }
    let bytes = std::fs::read(path).with_context(|| format!("read config {}", path.display()))?;
    let parsed: ConfigFile = match path.extension().and_then(|value| value.to_str()) {
        Some("json") => serde_json::from_slice(&bytes).context("parse JSON config")?,
        _ => serde_yaml::from_slice(&bytes).context("parse YAML config")?,
    };
    Ok(apply_config_file(Config::default(), parsed))
}

fn apply_config_file(mut cfg: Config, file: ConfigFile) -> Config {
    if let Some(value) = file.root {
        cfg.root = value;
    }
    if let Some(value) = file.workspace {
        cfg.workspace = value;
    }
    if let Some(value) = file.baseline {
        cfg.baseline = value;
    }
    if let Some(value) = file.provider {
        cfg.provider = value;
    }
    if let Some(value) = file.target {
        cfg.target = value.clone();
        cfg.judge = value;
    }
    if let Some(value) = file.judge {
        cfg.judge = value;
    }
    if let Some(value) = file.base_url {
        cfg.base_url = value;
    }
    if let Some(value) = file.api_key_env {
        cfg.api_key_env = value;
    }
    if let Some(value) = file.skills {
        cfg.skills = value;
    }
    if let Some(value) = file.eval_ids {
        cfg.eval_ids = value;
    }
    if let Some(value) = file.min_pass {
        cfg.min_pass = value;
    }
    if let Some(value) = file.min_delta {
        cfg.min_delta = value;
    }
    if let Some(value) = file.target_params {
        cfg.target_params = value;
    }
    if let Some(value) = file.judge_params {
        cfg.judge_params = value;
    }
    if let Some(value) = file.log_format {
        cfg.log_format = value;
    }
    if let Some(value) = file.log_file {
        cfg.log_file = value;
    }
    if let Some(value) = file.output {
        cfg.output = value;
    }
    cfg
}

pub fn validate_config(cfg: &Config) -> Result<()> {
    if cfg.root.as_os_str().is_empty() {
        bail!("root is required");
    }
    if cfg.workspace.as_os_str().is_empty() {
        bail!("workspace is required");
    }
    if cfg.target.is_empty() {
        bail!("target model is required");
    }
    if cfg.judge.is_empty() {
        bail!("judge model is required");
    }
    if !(0.0..=1.0).contains(&cfg.min_pass) {
        bail!("min pass must be between 0 and 1");
    }
    if !(0.0..=1.0).contains(&cfg.min_delta) {
        bail!("min delta must be between 0 and 1");
    }
    if !["", "auto", "json", "pretty"].contains(&cfg.log_format.as_str()) {
        bail!("log format must be auto, json, or pretty");
    }
    if !["", "text", "json", "markdown"].contains(&cfg.output.as_str()) {
        bail!("output format must be text, json, or markdown");
    }
    Ok(())
}

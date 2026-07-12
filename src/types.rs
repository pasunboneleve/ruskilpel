use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub type Params = BTreeMap<String, Value>;

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub root: PathBuf,
    pub workspace: PathBuf,
    pub baseline: bool,
    pub provider: String,
    pub target: String,
    pub judge: String,
    pub base_url: String,
    pub api_key_env: String,
    pub skills: Vec<String>,
    pub eval_ids: Vec<String>,
    pub min_pass: f64,
    pub min_delta: f64,
    pub target_params: Params,
    pub judge_params: Params,
    pub log_format: String,
    pub log_file: PathBuf,
    pub output: String,
    pub emit_annotations: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            root: PathBuf::from("."),
            workspace: PathBuf::from(".skilpel"),
            baseline: true,
            provider: "openai".to_string(),
            target: "gpt-4o-mini".to_string(),
            judge: "gpt-4o-mini".to_string(),
            base_url: String::new(),
            api_key_env: String::new(),
            skills: Vec::new(),
            eval_ids: Vec::new(),
            min_pass: 0.90,
            min_delta: 0.20,
            target_params: Params::new(),
            judge_params: Params::new(),
            log_format: "auto".to_string(),
            log_file: PathBuf::new(),
            output: "text".to_string(),
            emit_annotations: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Skill {
    pub name: String,
    pub rel_path: PathBuf,
    pub dir: PathBuf,
    pub description: String,
    pub body: String,
    pub evals: Vec<EvalCase>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EvalCase {
    pub id: String,
    pub name: String,
    pub prompt: String,
    pub expected_output: String,
    pub files: Vec<PathBuf>,
    pub assertions: Vec<String>,
    pub params: Params,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
pub enum Mode {
    WithSkill,
    WithoutSkill,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WithSkill => "with_skill",
            Self::WithoutSkill => "without_skill",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompletionRequest {
    pub model: String,
    pub system: String,
    pub user: String,
    pub params: Params,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompletionResult {
    pub output: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssertionResult {
    pub text: String,
    pub passed: bool,
    pub evidence: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GradeSummary {
    pub passed: usize,
    pub failed: usize,
    pub total: usize,
    pub pass_rate: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Grading {
    pub assertion_results: Vec<AssertionResult>,
    pub summary: GradeSummary,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PromptRecord {
    pub system: String,
    pub user: String,
    pub judge: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Timing {
    pub duration_ms: u128,
    pub total_tokens: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModeRun {
    pub output: String,
    pub timing: Timing,
    pub grading: Grading,
    pub artifact: PathBuf,
    pub prompt: PromptRecord,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunResult {
    pub skill: String,
    pub skill_path: PathBuf,
    pub eval_id: String,
    pub eval_name: String,
    pub eval_slug: String,
    pub mode_results: Vec<(Mode, ModeRun)>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunWarning {
    pub skill: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SkillSummary {
    pub skill: String,
    pub rel_path: PathBuf,
    pub evals: usize,
    pub passed: usize,
    pub failed: usize,
    pub with_skill_pass_rate: f64,
    pub without_skill_pass_rate: f64,
    pub delta: f64,
    pub benchmark_path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GateSummary {
    pub min_pass: f64,
    pub min_delta: f64,
    pub baseline: bool,
    pub passed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Summary {
    pub passed: usize,
    pub failed: usize,
    pub warnings: Vec<RunWarning>,
    pub skills: Vec<SkillSummary>,
    pub root: PathBuf,
    pub workspace: PathBuf,
    pub gates: GateSummary,
    pub gate_failures: Vec<String>,
    pub started_at: DateTime<Utc>,
    pub completed_at: DateTime<Utc>,
}

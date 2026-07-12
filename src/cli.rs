use crate::config::{load_config, validate_config};
use crate::provider::provider_names_text;
use crate::report::{render_annotations, render_final_summary};
use crate::run::run;
use crate::types::Config;
use std::path::PathBuf;

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn execute(raw_args: Vec<String>) -> i32 {
    match execute_inner(raw_args) {
        Ok(code) => code,
        Err(err) => {
            println!("{err:#}");
            2
        }
    }
}

fn execute_inner(raw_args: Vec<String>) -> anyhow::Result<i32> {
    let args = expand_equals_args(raw_args);
    match args.as_slice() {
        [] => {
            print!("{ROOT_HELP}");
            return Ok(0);
        }
        [arg] if arg == "--help" || arg == "-h" || arg == "help" => {
            print!("{ROOT_HELP}");
            return Ok(0);
        }
        [arg] if arg == "version" || arg == "--version" || arg == "-v" => {
            println!("ruskilpel {VERSION}");
            return Ok(0);
        }
        _ => {}
    }
    let (global_cfg, rest) = parse_global_args(Config::default(), &args)?;
    match rest.as_slice() {
        [command, tail @ ..] if command == "run" => {
            if tail.iter().any(|arg| arg == "--help" || arg == "-h") {
                print!("{}", run_help());
                return Ok(0);
            }
            run_command(global_cfg, tail)
        }
        [command, ..] => {
            println!("unknown command: {command}");
            Ok(2)
        }
        [] => {
            print!("{ROOT_HELP}");
            Ok(0)
        }
    }
}

fn run_command(base: Config, args: &[String]) -> anyhow::Result<i32> {
    let cfg = parse_run_args(base, args)?;
    validate_config(&cfg)?;
    let (summary, passed, progress_was_visible) = run(&cfg)?;
    print!(
        "{}",
        render_final_summary(&summary, &cfg.output, progress_was_visible)?
    );
    if cfg.emit_annotations {
        print!("{}", render_annotations(&summary));
    }
    Ok(if passed { 0 } else { 1 })
}

fn parse_global_args(mut cfg: Config, args: &[String]) -> anyhow::Result<(Config, Vec<String>)> {
    let mut rest = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--output" | "-o" => {
                let value = require_value(args, index)?;
                cfg.output = value.to_string();
                index += 2;
            }
            "--emit-annotations" => {
                cfg.emit_annotations = true;
                index += 1;
            }
            _ => {
                rest.extend_from_slice(&args[index..]);
                break;
            }
        }
    }
    Ok((cfg, rest))
}

fn parse_run_args(base: Config, args: &[String]) -> anyhow::Result<Config> {
    let mut cfg = if let Some(path) = find_config_path(args) {
        let mut loaded = load_config(&path)?;
        loaded.output = base.output;
        loaded.emit_annotations = base.emit_annotations;
        loaded
    } else {
        base
    };
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--config" | "-c" => index += 2,
            "--root" => {
                cfg.root = PathBuf::from(require_value(args, index)?);
                index += 2;
            }
            "--workspace" => {
                cfg.workspace = PathBuf::from(require_value(args, index)?);
                index += 2;
            }
            "--provider" => {
                cfg.provider = require_value(args, index)?.to_string();
                index += 2;
            }
            "--target" => {
                let value = require_value(args, index)?.to_string();
                if cfg.judge == Config::default().target {
                    cfg.judge = value.clone();
                }
                cfg.target = value;
                index += 2;
            }
            "--judge" => {
                cfg.judge = require_value(args, index)?.to_string();
                index += 2;
            }
            "--base-url" => {
                cfg.base_url = require_value(args, index)?.to_string();
                index += 2;
            }
            "--api-key-env" => {
                cfg.api_key_env = require_value(args, index)?.to_string();
                index += 2;
            }
            "--skill" => {
                cfg.skills.push(require_value(args, index)?.to_string());
                index += 2;
            }
            "--eval-id" => {
                cfg.eval_ids.push(require_value(args, index)?.to_string());
                index += 2;
            }
            "--min-pass" => {
                cfg.min_pass = require_value(args, index)?.parse()?;
                index += 2;
            }
            "--min-delta" => {
                cfg.min_delta = require_value(args, index)?.parse()?;
                index += 2;
            }
            "--output" | "-o" => {
                cfg.output = require_value(args, index)?.to_string();
                index += 2;
            }
            "--baseline" => {
                cfg.baseline = true;
                index += 1;
            }
            "--no-baseline" => {
                cfg.baseline = false;
                index += 1;
            }
            "--log-format" => {
                cfg.log_format = require_value(args, index)?.to_string();
                index += 2;
            }
            "--log-file" => {
                cfg.log_file = PathBuf::from(require_value(args, index)?);
                index += 2;
            }
            "--emit-annotations" => {
                cfg.emit_annotations = true;
                index += 1;
            }
            flag if flag.starts_with("--") => anyhow::bail!("unknown option: {flag}"),
            skill => {
                cfg.skills.push(skill.to_string());
                index += 1;
            }
        }
    }
    Ok(cfg)
}

fn require_value(args: &[String], index: usize) -> anyhow::Result<&str> {
    args.get(index + 1)
        .map(String::as_str)
        .ok_or_else(|| anyhow::anyhow!("{} requires a value", args[index]))
}

fn find_config_path(args: &[String]) -> Option<PathBuf> {
    args.windows(2).find_map(|window| match window {
        [flag, value] if flag == "--config" || flag == "-c" => Some(PathBuf::from(value)),
        _ => None,
    })
}

fn expand_equals_args(args: Vec<String>) -> Vec<String> {
    args.into_iter()
        .flat_map(|arg| {
            if let Some((flag, value)) = arg.split_once('=')
                && VALUE_FLAGS.contains(&flag)
            {
                return vec![flag.to_string(), value.to_string()];
            }
            vec![arg]
        })
        .collect()
}

const VALUE_FLAGS: &[&str] = &[
    "--output",
    "--config",
    "--root",
    "--workspace",
    "--provider",
    "--target",
    "--judge",
    "--base-url",
    "--api-key-env",
    "--skill",
    "--eval-id",
    "--min-pass",
    "--min-delta",
    "--log-format",
    "--log-file",
];

const ROOT_HELP: &str = "ruskilpel evaluates Codex-style skills by running evals with and without the skill, then judging whether the skill improved the result.\n\
\n\
Usage:\n\
  ruskilpel [flags]\n\
  ruskilpel [command]\n\
\n\
Available Commands:\n\
  help      Help about any command\n\
  run       Run skill evals\n\
  version   Print version\n\
\n\
Flags:\n\
      --emit-annotations   emit GitHub Actions workflow command annotations (::error) alongside normal output\n\
  -h, --help               help for ruskilpel\n\
  -o, --output FORMAT      output format: text, json, or markdown (default \"text\")\n\
  -v, --version            version for ruskilpel\n\
\n\
Use \"ruskilpel [command] --help\" for more information about a command.\n";

fn run_help() -> String {
    format!(
        "ruskilpel evaluates Codex-style skills by running each eval with and without\n\
the skill, then judging whether the skill improved the result.\n\
\n\
Usage:\n\
  ruskilpel run [options] [skill-relpath ...]\n\
  ruskilpel version\n\
  ruskilpel help\n\
  ruskilpel --help\n\
\n\
Typical run:\n\
  OPENAI_API_KEY=... ruskilpel run \\\n\
    --root ./skills \\\n\
    --skill shell-script \\\n\
    --eval-id new-script-strict-mode \\\n\
    --workspace ./.skilpel \\\n\
    --provider openai \\\n\
    --target gpt-4o-mini \\\n\
    --judge gpt-4o-mini \\\n\
    --baseline \\\n\
    --min-pass 0.90 \\\n\
    --min-delta 0.20\n\
\n\
Config file:\n\
  ruskilpel run --config skilpel.yaml\n\
\n\
  root: ./skills\n\
  workspace: ./.skilpel\n\
  baseline: true\n\
  provider: openai\n\
  target: gpt-4o-mini\n\
  judge: gpt-4o-mini\n\
  minPass: 0.90\n\
  minDelta: 0.20\n\
\n\
Providers:\n\
  openai     OpenAI-compatible, default OPENAI_API_KEY, https://api.openai.com/v1\n\
  xai        OpenAI-compatible xAI, default XAI_API_KEY, https://api.x.ai/v1\n\
  qwen       OpenAI-compatible DashScope, default DASHSCOPE_API_KEY, https://dashscope.aliyuncs.com/compatible-mode/v1\n\
  anthropic  Anthropic Messages API, default ANTHROPIC_API_KEY\n\
  claude     Alias for anthropic, default ANTHROPIC_API_KEY\n\
  gemini     Google Generative Language API, default GEMINI_API_KEY\n\
\n\
Provider plugins: {}\n\
\n\
Use --api-key-env to override the environment variable. Use --base-url to\n\
override endpoints for these providers:\n\
  anthropic, claude, openai, qwen, xai\n\
Gemini uses the Gemini API backend and does not accept --base-url.\n\
\n\
Eval files:\n\
  ruskilpel looks inside each skill for <skill>/evals/evals.yaml, then\n\
  <skill>/evals/evals.yml, then <skill>/evals/evals.json. YAML and JSON use the\n\
  same structure. Use --root or config root to choose the skills tree; without\n\
  --skill, ruskilpel walks that tree for directories containing SKILL.md.\n\
\n\
Run modes:\n\
  with_skill     The skill body is sent as the system instruction.\n\
  without_skill  The same user prompt is sent without the skill when baseline\n\
                 is enabled.\n\
\n\
Gates:\n\
  --min-pass sets the minimum pass rate for with_skill results.\n\
  --min-delta sets the minimum pass-rate improvement over without_skill.\n\
  --no-baseline disables without_skill runs and baseline-delta gates.\n\
\n\
Artifacts:\n\
  The workspace receives summary.json plus per-skill and per-eval JSON artifacts\n\
  containing prompts, outputs, timing, grading, and gate details.\n\
\n\
Logs:\n\
  During runs, ruskilpel writes progress logs to stderr. Use --log-format=json\n\
  for GCP-readable JSON lines, --log-format=pretty for terminal progress, or\n\
  --log-format=auto to choose pretty only when stderr is an interactive\n\
  terminal. Use --log-file to also write structured JSON progress logs to a file.\n",
        provider_names_text()
    )
}

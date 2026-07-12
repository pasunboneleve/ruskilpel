use crate::types::{Config, RunResult, RunWarning, Summary};
use anyhow::{Context, Result};
use indicatif::{ProgressBar, ProgressStyle};
use is_terminal::IsTerminal;
use serde_json::{Value, json};
use std::fs::OpenOptions;
use std::io::{Write, stderr};
use std::path::Path;

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const GREEN: &str = "\x1b[32m";
const RED: &str = "\x1b[31m";
const CYAN: &str = "\x1b[36m";
const YELLOW: &str = "\x1b[33m";

pub struct Progress {
    cfg: Config,
    format: String,
    bar: Option<ProgressBar>,
    done: u64,
    warnings_header: bool,
    evals_header: bool,
}

impl Progress {
    pub fn start(cfg: &Config, skill_count: usize, eval_count: usize) -> Result<Self> {
        let format = effective_format(&cfg.log_format);
        prepare_log_file(&cfg.log_file)?;
        let mut progress = Self {
            cfg: cfg.clone(),
            format: format.clone(),
            bar: None,
            done: 0,
            warnings_header: false,
            evals_header: false,
        };
        progress.emit(
            json!({"event": "configuration", "skills": skill_count, "evals": eval_count}),
            &format!(
                "{BOLD}Validating skills: {}{RESET}\n\n{BOLD}Configuration{RESET}\n  {CYAN}ℹ  {} skill{}, {} eval{}{RESET}\n  {CYAN}ℹ  provider={} target={} judge={} without_skill={}{RESET}",
                cfg.root.display(),
                skill_count,
                plural_s(skill_count),
                eval_count,
                plural_s(eval_count),
                cfg.provider,
                cfg.target,
                cfg.judge,
                cfg.baseline
            ),
        )?;
        progress.emit_structured(json!({
            "event": "provider",
            "provider": cfg.provider,
            "target": cfg.target,
            "judge": cfg.judge,
            "without_skill": cfg.baseline,
        }))?;
        if format == "pretty" {
            let bar = ProgressBar::new(eval_count as u64);
            bar.set_style(
                ProgressStyle::with_template("{spinner:.green} [{bar:36.green/black}] {pos}/{len}")
                    .unwrap()
                    .progress_chars("█─"),
            );
            bar.enable_steady_tick(std::time::Duration::from_millis(120));
            progress.bar = Some(bar);
        }
        Ok(progress)
    }

    pub fn log_warnings(&mut self, warnings: &[RunWarning]) -> Result<()> {
        for warning in warnings {
            if !self.warnings_header && self.format == "pretty" {
                eprintln!("\n{BOLD}Warnings{RESET}");
                self.warnings_header = true;
            }
            self.emit_structured(
                json!({"event": "warning", "skill": warning.skill, "message": warning.message}),
            )?;
            if self.format == "pretty" {
                eprintln!("  {YELLOW}⚠ {}: {}{RESET}", warning.skill, warning.message);
            }
        }
        Ok(())
    }

    pub fn log_eval_result(&mut self, result: &RunResult) -> Result<()> {
        if !self.evals_header && self.format == "pretty" {
            eprintln!("\n{BOLD}Evals{RESET}");
            self.evals_header = true;
        }
        self.done += 1;
        let (passed, failed, with_rate) = result
            .mode_results
            .iter()
            .find(|(mode, _)| mode.as_str() == "with_skill")
            .map(|(_, mode_run)| {
                (
                    mode_run.grading.summary.passed,
                    mode_run.grading.summary.failed,
                    mode_run.grading.summary.pass_rate,
                )
            })
            .unwrap_or((0, 0, 0.0));
        let without_rate = result
            .mode_results
            .iter()
            .find(|(mode, _)| mode.as_str() == "without_skill")
            .map(|(_, mode_run)| mode_run.grading.summary.pass_rate)
            .unwrap_or(0.0);
        self.emit_structured(json!({
            "event": "eval_completed",
            "rel_path": result.skill_path,
            "eval_id": result.eval_id,
            "eval_name": result.eval_name,
            "eval_slug": result.eval_slug,
            "passed": passed,
            "failed": failed,
            "with_skill_pass_rate": with_rate,
            "without_skill_pass_rate": without_rate,
            "delta": with_rate - without_rate,
            "done": self.done,
        }))?;
        if self.format == "pretty" {
            let (icon, color) = if failed == 0 {
                ("✓", GREEN)
            } else {
                ("✗", RED)
            };
            let label = if result.eval_id.is_empty() {
                &result.eval_slug
            } else {
                &result.eval_id
            };
            eprintln!(
                "  {color}{icon} {} / {label}:{RESET} {passed} passed, {failed} failed",
                result.skill_path.display()
            );
            eprintln!(
                "    {CYAN}with:{RESET} {BOLD}{}{RESET}",
                format_rate(with_rate)
            );
            if result
                .mode_results
                .iter()
                .any(|(mode, _)| mode.as_str() == "without_skill")
            {
                eprintln!(
                    "    {CYAN}without:{RESET} {BOLD}{}{RESET}",
                    format_rate(without_rate)
                );
                eprintln!(
                    "    {CYAN}delta:{RESET} {BOLD}{}{RESET}",
                    format_rate(with_rate - without_rate)
                );
            } else {
                eprintln!("    {CYAN}without:{RESET} {BOLD}-{RESET}");
                eprintln!("    {CYAN}delta:{RESET} {BOLD}-{RESET}");
            }
        }
        if let Some(bar) = &self.bar {
            bar.set_position(self.done);
        }
        Ok(())
    }

    pub fn log_complete(&mut self, summary: &Summary, passed: bool) -> Result<()> {
        self.close();
        self.emit_structured(json!({
            "event": "run_completed",
            "passed": passed,
            "total_passed": summary.passed,
            "total_failed": summary.failed,
            "gate_failures": summary.gate_failures,
        }))
    }

    pub fn close(&mut self) {
        if let Some(bar) = self.bar.take() {
            bar.finish_and_clear();
        }
        let _ = stderr().flush();
    }

    pub fn visible(&self) -> bool {
        self.format == "pretty"
    }

    fn emit(&mut self, value: Value, pretty_block: &str) -> Result<()> {
        self.emit_structured(value)?;
        if self.format == "pretty" {
            eprintln!("{pretty_block}");
        }
        Ok(())
    }

    fn emit_structured(&self, value: Value) -> Result<()> {
        if !self.cfg.log_file.as_os_str().is_empty() {
            append_json_line(&self.cfg.log_file, &value)?;
        }
        if self.format == "json" {
            eprintln!("{}", serde_json::to_string(&value)?);
        }
        Ok(())
    }
}

fn effective_format(requested: &str) -> String {
    match requested {
        "pretty" => "pretty".to_string(),
        "json" => "json".to_string(),
        "" | "auto" => {
            if std::io::stderr().is_terminal() {
                "pretty".to_string()
            } else {
                "json".to_string()
            }
        }
        other => other.to_string(),
    }
}

fn prepare_log_file(path: &Path) -> Result<()> {
    if path.as_os_str().is_empty() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    std::fs::write(path, "").with_context(|| format!("write {}", path.display()))
}

fn append_json_line(path: &Path, value: &Value) -> Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("open {}", path.display()))?;
    writeln!(file, "{}", serde_json::to_string(value)?).context("write progress log")
}

fn plural_s(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

fn format_rate(value: f64) -> String {
    format!("{}%", (value * 100.0).round() as i64)
}

use crate::artifacts::{
    benchmark_path, run_result_json, skill_summary_json, summary_json, write_json_file,
    write_mode_artifacts,
};
use crate::grading::{clean_judge_json, fail_closed_grading, parse_grading};
use crate::progress::Progress;
use crate::prompt::{judge_prompt, skill_system_prompt, user_prompt};
use crate::provider::Provider;
use crate::skill::discover_skills;
use crate::slug::{eval_slug, slugify};
use crate::types::{
    CompletionRequest, Config, EvalCase, GateSummary, Mode, ModeRun, PromptRecord, RunResult,
    Skill, SkillSummary, Summary, Timing,
};
use anyhow::Result;
use chrono::Utc;
use std::path::Path;
use std::time::Instant;

pub fn run(cfg: &Config) -> Result<(Summary, bool, bool)> {
    let provider = Provider::new(cfg)?;
    run_with_provider(cfg, &provider)
}

fn run_with_provider(cfg: &Config, provider: &Provider) -> Result<(Summary, bool, bool)> {
    let started = Utc::now();
    std::fs::create_dir_all(&cfg.workspace)?;
    let (skills, warnings) = discover_skills(&cfg.root, &cfg.skills, &cfg.eval_ids)?;
    let eval_count = skills.iter().map(|skill| skill.evals.len()).sum();
    let mut progress = Progress::start(cfg, skills.len(), eval_count)?;
    progress.log_warnings(&warnings)?;
    let result = (|| {
        let mut skill_summaries = Vec::new();
        for skill in &skills {
            skill_summaries.push(run_skill_one(
                cfg,
                &mut progress,
                provider,
                &cfg.workspace,
                skill,
            )?);
        }
        let completed = Utc::now();
        let failures = gate_failures(&skill_summaries, cfg);
        let gates = GateSummary {
            min_pass: cfg.min_pass,
            min_delta: cfg.min_delta,
            baseline: cfg.baseline,
            passed: failures.is_empty(),
        };
        let summary = Summary {
            passed: skill_summaries.iter().map(|skill| skill.passed).sum(),
            failed: skill_summaries.iter().map(|skill| skill.failed).sum(),
            warnings,
            skills: skill_summaries,
            root: cfg.root.clone(),
            workspace: cfg.workspace.clone(),
            gates,
            gate_failures: failures,
            started_at: started,
            completed_at: completed,
        };
        write_json_file(
            &cfg.workspace.join("summary.json"),
            &summary_json(&summary)?,
        )?;
        let passed = summary.gates.passed;
        progress.log_complete(&summary, passed)?;
        let visible = progress.visible();
        Ok((summary, passed, visible))
    })();
    progress.close();
    result
}

fn run_skill_one(
    cfg: &Config,
    progress: &mut Progress,
    provider: &Provider,
    workspace: &Path,
    skill: &Skill,
) -> Result<SkillSummary> {
    let mut results = Vec::new();
    for (index, eval) in skill.evals.iter().enumerate() {
        results.push(run_eval(
            cfg, progress, provider, workspace, skill, eval, index,
        )?);
    }
    let with_rates = results
        .iter()
        .filter_map(|result| {
            mode_result(result, Mode::WithSkill).map(|run| run.grading.summary.pass_rate)
        })
        .collect::<Vec<_>>();
    let without_rates = results
        .iter()
        .filter_map(|result| {
            mode_result(result, Mode::WithoutSkill).map(|run| run.grading.summary.pass_rate)
        })
        .collect::<Vec<_>>();
    let passed = results
        .iter()
        .filter_map(|result| {
            mode_result(result, Mode::WithSkill).map(|run| run.grading.summary.passed)
        })
        .sum();
    let failed = results
        .iter()
        .filter_map(|result| {
            mode_result(result, Mode::WithSkill).map(|run| run.grading.summary.failed)
        })
        .sum();
    let with_rate = mean(&with_rates);
    let without_rate = mean(&without_rates);
    let summary = SkillSummary {
        skill: skill.name.clone(),
        rel_path: skill.rel_path.clone(),
        evals: skill.evals.len(),
        passed,
        failed,
        with_skill_pass_rate: with_rate,
        without_skill_pass_rate: without_rate,
        delta: with_rate - without_rate,
        benchmark_path: benchmark_path(workspace, skill),
    };
    write_json_file(&summary.benchmark_path, &skill_summary_json(&summary)?)?;
    Ok(summary)
}

fn run_eval(
    cfg: &Config,
    progress: &mut Progress,
    provider: &Provider,
    workspace: &Path,
    skill: &Skill,
    eval: &EvalCase,
    index: usize,
) -> Result<RunResult> {
    let slug = eval_slug(eval, index);
    let modes = if cfg.baseline {
        vec![Mode::WithSkill, Mode::WithoutSkill]
    } else {
        vec![Mode::WithSkill]
    };
    let mut mode_results = Vec::new();
    for mode in modes {
        let mode_run = run_mode(cfg, provider, skill, eval, mode)?;
        let artifact = write_mode_artifacts(workspace, skill, &slug, mode, &mode_run)?;
        mode_results.push((
            mode,
            ModeRun {
                artifact,
                ..mode_run
            },
        ));
    }
    let result = RunResult {
        skill: skill.name.clone(),
        skill_path: skill.rel_path.clone(),
        eval_id: eval.id.clone(),
        eval_name: eval.name.clone(),
        eval_slug: slug.clone(),
        mode_results,
    };
    let result_path = workspace
        .join(slugify(
            &skill.rel_path.display().to_string(),
            &slugify(&skill.name, "skill"),
        ))
        .join(&slug)
        .join("result.json");
    write_json_file(&result_path, &run_result_json(&result)?)?;
    progress.log_eval_result(&result)?;
    Ok(result)
}

fn run_mode(
    cfg: &Config,
    provider: &Provider,
    skill: &Skill,
    eval: &EvalCase,
    mode: Mode,
) -> Result<ModeRun> {
    let user = user_prompt(skill, eval)?;
    let system = if mode == Mode::WithSkill {
        skill_system_prompt(skill)
    } else {
        String::new()
    };
    let started = Instant::now();
    let completion = provider.complete(&CompletionRequest {
        model: cfg.target.clone(),
        system: system.clone(),
        user: user.clone(),
        params: merge_params(&cfg.target_params, &eval.params),
    })?;
    let duration_ms = started.elapsed().as_millis();
    let judge = judge_prompt(eval, &completion.output);
    let judged = provider.complete(&CompletionRequest {
        model: cfg.judge.clone(),
        system: String::new(),
        user: judge.clone(),
        params: cfg.judge_params.clone(),
    })?;
    let grading = match parse_grading(&clean_judge_json(&judged.output), &eval.assertions) {
        Ok(value) => value,
        Err(err) => fail_closed_grading(&eval.assertions, &judged.output, &err.to_string()),
    };
    Ok(ModeRun {
        output: completion.output,
        timing: Timing {
            duration_ms,
            total_tokens: completion.input_tokens + completion.output_tokens,
        },
        grading,
        artifact: std::path::PathBuf::new(),
        prompt: PromptRecord {
            system,
            user,
            judge,
        },
    })
}

fn gate_failures(skills: &[SkillSummary], cfg: &Config) -> Vec<String> {
    let mut failures = Vec::new();
    for skill in skills {
        if skill.failed > 0 {
            failures.push(format!(
                "{} has {} failed with_skill assertions",
                skill.rel_path.display(),
                skill.failed
            ));
        }
        if skill.with_skill_pass_rate < cfg.min_pass {
            failures.push(format!(
                "{} with_skill pass rate {} < {}",
                skill.rel_path.display(),
                show_rate(skill.with_skill_pass_rate),
                show_rate(cfg.min_pass)
            ));
        }
        if cfg.baseline && skill.delta < cfg.min_delta {
            failures.push(format!(
                "{} baseline delta {} < {}",
                skill.rel_path.display(),
                show_rate(skill.delta),
                show_rate(cfg.min_delta)
            ));
        }
    }
    failures
}

fn mode_result(result: &RunResult, mode: Mode) -> Option<&ModeRun> {
    result
        .mode_results
        .iter()
        .find(|(candidate, _)| *candidate == mode)
        .map(|(_, run)| run)
}

fn merge_params(
    base: &crate::types::Params,
    override_params: &crate::types::Params,
) -> crate::types::Params {
    let mut merged = base.clone();
    for (key, value) in override_params {
        merged.insert(key.clone(), value.clone());
    }
    merged
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

fn show_rate(value: f64) -> String {
    format!("{}", (value * 1000.0).round() / 1000.0)
}

use crate::artifacts::summary_json;
use crate::types::{SkillSummary, Summary};
use anyhow::Result;

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const GREEN: &str = "\x1b[32m";
const RED: &str = "\x1b[31m";
const CYAN: &str = "\x1b[36m";
const DIVIDER: &str = "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━";

pub fn render_summary(summary: &Summary, format: &str) -> Result<String> {
    match format {
        "json" => Ok(format!(
            "{}\n",
            serde_json::to_string(&summary_json(summary)?)?
        )),
        "markdown" => Ok(markdown_summary(summary)),
        _ => Ok(text_summary(summary)),
    }
}

pub fn render_final_summary(
    summary: &Summary,
    format: &str,
    progress_was_visible: bool,
) -> Result<String> {
    match (format, progress_was_visible) {
        ("", true) | ("text", true) => Ok(text_final_summary(summary)),
        _ => render_summary(summary, format),
    }
}

fn text_summary(summary: &Summary) -> String {
    let mut lines = vec![
        String::new(),
        format!("{BOLD}Validating skills: {}{RESET}", report_path(summary)),
        String::new(),
        format!("{BOLD}Evals{RESET}"),
    ];
    for skill in &summary.skills {
        lines.extend(text_skill(skill));
    }
    lines.push(String::new());
    lines.push(DIVIDER.to_string());
    lines.push(String::new());
    lines.push(format!("{BOLD}Gates{RESET}"));
    lines.extend(gate_lines(summary));
    lines.push(String::new());
    lines.push(result_line(summary));
    lines.push(String::new());
    lines.join("\n") + "\n"
}

fn text_final_summary(summary: &Summary) -> String {
    let mut lines = vec![
        String::new(),
        DIVIDER.to_string(),
        String::new(),
        format!("{BOLD}Gates{RESET}"),
    ];
    lines.extend(gate_lines(summary));
    lines.push(String::new());
    lines.push(result_line(summary));
    lines.push(String::new());
    lines.join("\n") + "\n"
}

fn text_skill(skill: &SkillSummary) -> Vec<String> {
    let (icon, color) = level_icon(skill.failed == 0);
    vec![
        format!(
            "  {color}{icon} {}:{RESET} {} passed, {} failed",
            skill.rel_path.display(),
            skill.passed,
            skill.failed
        ),
        rate_row("with", skill.with_skill_pass_rate),
        rate_row("without", skill.without_skill_pass_rate),
        rate_row("delta", skill.delta),
    ]
}

fn gate_lines(summary: &Summary) -> Vec<String> {
    let mut lines = vec![gate_row(
        "minimum pass rate",
        summary.gates.min_pass,
        summary
            .skills
            .iter()
            .all(|skill| skill.with_skill_pass_rate >= summary.gates.min_pass),
    )];
    if summary.gates.baseline {
        lines.push(gate_row(
            "minimum delta",
            summary.gates.min_delta,
            summary
                .skills
                .iter()
                .all(|skill| skill.delta >= summary.gates.min_delta),
        ));
    } else {
        lines.push(format!(
            "  {CYAN}ℹ without_skill disabled; delta gate skipped{RESET}"
        ));
    }
    lines.extend(
        summary
            .gate_failures
            .iter()
            .map(|failure| format!("  {RED}✗ {failure}{RESET}")),
    );
    lines
}

fn markdown_summary(summary: &Summary) -> String {
    let mut lines = vec![
        format!("## Validating skills: {}", summary.root.display()),
        String::new(),
        "### Evals".to_string(),
    ];
    lines.extend(summary.skills.iter().map(markdown_skill));
    lines.push(String::new());
    lines.push("### Gates".to_string());
    if summary.gate_failures.is_empty() {
        lines.push("- All gates passed.".to_string());
    } else {
        lines.extend(
            summary
                .gate_failures
                .iter()
                .map(|failure| format!("- {failure}")),
        );
    }
    lines.push(String::new());
    lines.push(if summary.gates.passed {
        "**Result: passed**".to_string()
    } else {
        "**Result: failed**".to_string()
    });
    lines.join("\n") + "\n"
}

fn markdown_skill(skill: &SkillSummary) -> String {
    let status = if skill.failed == 0 {
        "passed"
    } else {
        "failed"
    };
    format!(
        "- **{}**: {}, {} passed, {} failed, with={}",
        skill.rel_path.display(),
        status,
        skill.passed,
        skill.failed,
        format_rate(skill.with_skill_pass_rate)
    )
}

pub fn render_annotations(summary: &Summary) -> String {
    summary
        .gate_failures
        .iter()
        .map(|failure| {
            format!(
                "::error title=skilpel gate failed::{}\n",
                failure
                    .replace('%', "%25")
                    .replace('\n', "%0A")
                    .replace('\r', "%0D")
            )
        })
        .collect()
}

fn rate_row(label: &str, rate: f64) -> String {
    format!(
        "    {CYAN}{label}:{RESET} {BOLD}{}{RESET}",
        format_rate(rate)
    )
}

fn gate_row(label: &str, threshold: f64, passed: bool) -> String {
    let (icon, color) = level_icon(passed);
    format!(
        "  {color}{icon} {label}:{RESET} threshold {}",
        format_rate(threshold)
    )
}

fn result_line(summary: &Summary) -> String {
    if summary.gates.passed {
        format!("{BOLD}{GREEN}Result: ✓ passed{RESET}")
    } else {
        let mut parts = Vec::new();
        if summary.failed > 0 {
            parts.push(format!(
                "{} failed assertion{}",
                summary.failed,
                plural_s(summary.failed)
            ));
        }
        if !summary.gate_failures.is_empty() {
            parts.push(format!(
                "{} gate failure{}",
                summary.gate_failures.len(),
                plural_s(summary.gate_failures.len())
            ));
        }
        format!("{BOLD}{RED}Result: ✗ {}{RESET}", parts.join(", "))
    }
}

fn level_icon(passed: bool) -> (&'static str, &'static str) {
    if passed { ("✓", GREEN) } else { ("✗", RED) }
}

fn format_rate(value: f64) -> String {
    format!("{}%", (value * 100.0).round() as i64)
}

fn report_path(summary: &Summary) -> String {
    if summary.root.as_os_str().is_empty() {
        summary.workspace.display().to_string()
    } else {
        summary.root.display().to_string()
    }
}

fn plural_s(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

use crate::types::{AssertionResult, GradeSummary, Grading};
use anyhow::{Result, anyhow, bail};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct JudgeResponse {
    assertion_results: Vec<RawAssertionResult>,
}

#[derive(Debug, Deserialize)]
struct RawAssertionResult {
    text: String,
    passed: bool,
    evidence: Option<String>,
}

pub fn parse_grading(raw: &str, assertions: &[String]) -> Result<Grading> {
    let parsed: JudgeResponse =
        serde_json::from_str(raw).map_err(|err| anyhow!("parse grading response: {err}"))?;
    if parsed.assertion_results.is_empty() && !assertions.is_empty() {
        bail!("grading response missing assertion_results");
    }
    let results = parsed
        .assertion_results
        .into_iter()
        .map(|result| AssertionResult {
            text: result.text,
            passed: result.passed,
            evidence: non_empty(
                result.evidence.unwrap_or_default(),
                "judge did not provide concrete evidence",
            ),
        })
        .collect::<Vec<_>>();
    Ok(normalize_grading(Grading {
        assertion_results: align(assertions, &results),
        summary: GradeSummary {
            passed: 0,
            failed: 0,
            total: 0,
            pass_rate: 0.0,
        },
    }))
}

fn align(assertions: &[String], results: &[AssertionResult]) -> Vec<AssertionResult> {
    let mut aligned = Vec::new();
    let mut used = Vec::new();
    for assertion in assertions {
        let exact = results
            .iter()
            .enumerate()
            .find(|(idx, result)| result.text == *assertion && !used.contains(idx))
            .map(|(idx, _)| idx);
        let positional = if used.len() < results.len() && used.len() < assertions.len() {
            Some(used.len())
        } else {
            None
        };
        if let Some(idx) = exact.or(positional) {
            let mut result = results[idx].clone();
            result.text = assertion.clone();
            aligned.push(result);
            used.push(idx);
        } else {
            aligned.push(AssertionResult {
                text: assertion.clone(),
                passed: false,
                evidence: "judge omitted this assertion result".to_string(),
            });
        }
    }
    aligned
}

pub fn clean_judge_json(output: &str) -> String {
    let trimmed = output.trim();
    let mut fences = Vec::new();
    let mut rest = trimmed;
    while let Some(start) = rest.find("```json") {
        let after_open = &rest[start..];
        let Some(line_end) = after_open.find('\n') else {
            break;
        };
        let body = &after_open[line_end + 1..];
        let Some(end) = body.find("```") else {
            break;
        };
        fences.push(body[..end].trim().to_string());
        rest = &body[end + 3..];
    }
    fences
        .last()
        .cloned()
        .unwrap_or_else(|| trimmed.to_string())
}

pub fn fail_closed_grading(assertions: &[String], output: &str, cause: &str) -> Grading {
    let evidence = format!(
        "judge returned unparseable response: {}; error: {}",
        truncate_text(output, 500),
        cause
    );
    normalize_grading(Grading {
        assertion_results: assertions
            .iter()
            .map(|assertion| AssertionResult {
                text: assertion.clone(),
                passed: false,
                evidence: evidence.clone(),
            })
            .collect(),
        summary: GradeSummary {
            passed: 0,
            failed: 0,
            total: 0,
            pass_rate: 0.0,
        },
    })
}

pub fn normalize_grading(mut grading: Grading) -> Grading {
    let passed = grading
        .assertion_results
        .iter()
        .filter(|result| result.passed)
        .count();
    let total = grading.assertion_results.len();
    let failed = total.saturating_sub(passed);
    let pass_rate = if total == 0 {
        0.0
    } else {
        passed as f64 / total as f64
    };
    grading.summary = GradeSummary {
        passed,
        failed,
        total,
        pass_rate,
    };
    grading
}

fn truncate_text(value: &str, max_len: usize) -> String {
    if value.chars().count() <= max_len {
        value.to_string()
    } else {
        format!("{}...", value.chars().take(max_len).collect::<String>())
    }
}

fn non_empty(value: String, fallback: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_last_json_fence() {
        let raw = "noise\n```json\n{\"a\":1}\n```\nmore\n```json\n{\"b\":2}\n```";
        assert_eq!(clean_judge_json(raw), "{\"b\":2}");
    }

    #[test]
    fn aligns_results_to_requested_assertions() {
        let assertions = vec!["first".to_string(), "second".to_string()];
        let raw = r#"{"assertion_results":[{"text":"second","passed":true,"evidence":"ok"},{"text":"first","passed":false,"evidence":"no"}]}"#;
        let grading = parse_grading(raw, &assertions).unwrap();
        assert_eq!(grading.assertion_results[0].text, "first");
        assert!(!grading.assertion_results[0].passed);
        assert_eq!(grading.assertion_results[1].text, "second");
        assert!(grading.assertion_results[1].passed);
        assert_eq!(grading.summary.passed, 1);
        assert_eq!(grading.summary.failed, 1);
    }
}

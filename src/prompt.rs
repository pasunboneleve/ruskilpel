use crate::types::{EvalCase, Skill};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

pub fn skill_system_prompt(skill: &Skill) -> String {
    let description = if skill.description.is_empty() {
        String::new()
    } else {
        format!("<description>{}</description>\n", skill.description)
    };
    format!(
        "<skill name={:?}>\n{}<instructions>\n{}\n</instructions>\n</skill>",
        skill.name, description, skill.body
    )
}

pub fn user_prompt(skill: &Skill, eval: &EvalCase) -> Result<String> {
    let mut prompt = eval.prompt.clone();
    for rel in &eval.files {
        let safe = safe_skill_path(&skill.dir, rel)?;
        let body = std::fs::read_to_string(&safe)
            .with_context(|| format!("read eval file {}", safe.display()))?;
        prompt.push_str(&format!(
            "\n\n<file path={:?}>\n{}\n</file>",
            rel.display().to_string(),
            body
        ));
    }
    Ok(prompt)
}

fn safe_skill_path(dir: &Path, rel: &Path) -> Result<PathBuf> {
    let base = dir
        .canonicalize()
        .with_context(|| format!("resolve {}", dir.display()))?;
    let full = base
        .join(rel)
        .canonicalize()
        .with_context(|| format!("resolve eval attachment {}", base.join(rel).display()))?;
    if full == base || full.starts_with(&base) {
        Ok(full)
    } else {
        bail!("eval file path escapes skill directory: {}", rel.display());
    }
}

pub fn judge_prompt(eval: &EvalCase, output: &str) -> String {
    let assertions =
        serde_json::to_string_pretty(&eval.assertions).unwrap_or_else(|_| "[]".to_string());
    format!(
        "You are grading an agentskills.io evaluation run.\n\
\n\
Grading principles:\n\
- Require concrete evidence for every PASS; quote or reference the output.\n\
- Do not give the benefit of the doubt.\n\
- PASS an assertion only if every condition in the assertion text holds.\n\
- A label without substance is a FAIL.\n\
\n\
Return only JSON. Use STRICT JSON only. No markdown. Shape:\n\
{{\"assertion_results\":[{{\"text\":\"...\",\"passed\":true,\"evidence\":\"...\"}}],\"summary\":{{\"passed\":0,\"failed\":0,\"total\":0,\"pass_rate\":0}}}}\n\
\n\
Rules:\n\
- Include every assertion exactly once and copy the full assertion text verbatim into text.\n\
- Use short concrete evidence: quote, snippet, or file reference.\n\
- Summary may be included, but it will be recomputed by the caller.\n\
\n\
Assertions:\n{}\n\
\n\
Model output:\n{}",
        assertions, output
    )
}

use crate::types::EvalCase;

pub fn slugify(value: &str, fallback: &str) -> String {
    let mut raw = String::new();
    let mut last_hyphen = false;
    for c in value.chars() {
        let next = if c.is_ascii_alphanumeric() {
            last_hyphen = false;
            c.to_ascii_lowercase()
        } else if !last_hyphen {
            last_hyphen = true;
            '-'
        } else {
            continue;
        };
        raw.push(next);
    }
    let limited = raw.trim_matches('-').chars().take(64).collect::<String>();
    let limited = limited.trim_matches('-').to_string();
    if limited.is_empty() {
        fallback.to_string()
    } else {
        limited
    }
}

pub fn eval_slug(eval: &EvalCase, index: usize) -> String {
    let (source, needs_index) = match (eval.name.is_empty(), eval.id.is_empty()) {
        (true, true) => (format!("eval-{}", index + 1), false),
        (true, false) => (format!("eval-{}", eval.id), false),
        (false, true) => (eval.name.clone(), true),
        (false, false) => (eval.name.clone(), false),
    };
    let base = slugify(&source, "eval");
    let with_index = if needs_index {
        format!("{}-{}", base, index + 1)
    } else {
        base
    };
    if with_index.starts_with("eval-") {
        with_index
    } else {
        format!("eval-{}", with_index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::EvalCase;

    fn eval(id: &str, name: &str) -> EvalCase {
        EvalCase {
            id: id.to_string(),
            name: name.to_string(),
            prompt: String::new(),
            expected_output: String::new(),
            files: Vec::new(),
            assertions: vec!["assertion".to_string()],
            params: Default::default(),
        }
    }

    #[test]
    fn slugifies_like_the_source_ports() {
        assert_eq!(
            slugify("Oiticica Style / Solecism", "skill"),
            "oiticica-style-solecism"
        );
        assert_eq!(slugify("!!!", "skill"), "skill");
    }

    #[test]
    fn eval_slug_prefers_eval_id_and_adds_eval_prefix() {
        assert_eq!(
            eval_slug(&eval("new-script-strict-mode", ""), 0),
            "eval-new-script-strict-mode"
        );
        assert_eq!(
            eval_slug(&eval("", "New Script Strict Mode"), 0),
            "eval-new-script-strict-mode-1"
        );
    }
}

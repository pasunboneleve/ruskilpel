# Changelog

All notable changes to this project are documented here.

## [Unreleased]

### Documentation

- Add source-parity README, CLI output, eval-file, changelog, and image documentation for the Rust port.

### Added

- Add GitHub Actions CI, release workflows, and an OpenAI canary fixture.
- Add the release-notes extraction script used by the source project.
- Add live terminal progress using `indicatif` rendering.

## [0.1.0] - 2026-07-12

### Added

- Create the initial `ruskilpel` Rust port with `run` support.
- Add skill and eval-case filtering through `--skill` and `--eval-id`.
- Add provider plugins for OpenAI, xAI, Qwen, Anthropic/Claude, and Gemini.
- Add `with_skill` and `without_skill` baseline comparison.
- Add pass-rate and baseline-delta gates with CI-friendly exit codes.
- Add JSON artifacts for run summaries, eval results, prompts, outputs, timings, and grading.
- Add YAML eval file support with `evals/evals.yaml` and `evals/evals.yml` precedence before `evals/evals.json`.
- Add text, JSON, and Markdown final summaries.
- Add `ruskilpel version` and `--version`.

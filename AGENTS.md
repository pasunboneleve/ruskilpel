# AGENTS.md

Repository-local instructions for work in `ruskilpel`.

## Porting Goal

- Treat `../skilpel` as the behavioral source of truth.
- Keep this implementation complete and comparable to the Go implementation, including CLI flags, config loading, eval parsing, provider request parameters, artifacts, exit codes, and terminal output.
- When behavior diverges intentionally, document the difference in the relevant code or user-facing help before claiming parity.

## Rust Tooling

- Use Cargo for builds and validation.
- Prefer package-backed JSON, YAML, HTTP, terminal, and filesystem handling over hand-rolled parsers or protocols.
- Keep data structures typed at the CLI, config, eval, artifact, and provider boundaries.
- Preserve useful error context with `anyhow::Context` or an equivalent Rust error boundary.

## CLI Output

- Preserve the Go CLI's human output shape and ANSI color behavior for text output and pretty progress.
- Keep script-oriented output available through JSON and Markdown formats.

## Validation

- Before claiming completion, run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`.
- Add or run focused checks that compare Rust behavior against Go or Haskell fixtures for config parsing, eval parsing, prompt construction, report rendering, and provider payload construction.

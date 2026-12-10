#!/usr/bin/env bash
# Reminds any agent editing a .rs file to follow the scadoshi-rust skill.
grep -Eq '"file_path" *: *"[^"]*\.rs"' && printf '%s\n' '{"hookSpecificOutput":{"hookEventName":"PreToolUse","additionalContext":"SCADOSHI-RUST: this is a Rust file. Load the scadoshi-rust:scadoshi-rust skill if not loaded this session. Clippy and the guards crate enforce the mechanical rules; beyond them: free functions module-qualified (fs::read, mem::take), and a cleanup never changes behavior. Before handing back: cargo +nightly fmt, clippy --all-targets -D warnings, tests, cargo doc."}}' || true

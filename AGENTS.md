# AGENTS.md — `love-mapping-software` (`prose-kg`)

> Scope: This file governs the `love-mapping-software` repository tree only.

## 1. Mission & Design Philosophy

`love-mapping-software` is a **deterministic-first, zero-LLM-at-runtime Knowledge-Graph LSP** (`prose-kg`) built for crafting personal love maps (and general technical/domain knowledge graphs) with a `rust-analyzer`-like experience in Neovim first, and a Tauri GUI later.

Core principles that govern every change:

- **Human authors the meaning; software removes the bookkeeping.** Never introduce runtime LLM dependencies into `kg-core` or `kg-lsp`. Suggestions, matching, validation, and highlighting must remain fast, deterministic, and inspectable.
- **Tension–Release ontology (ADR-03).** Relationships are categorized into **Stage** (static structure), **Tension** (causes, risks, contradictions, negative constraints), and **Release** (evidence, mitigations, solutions). Preserve negative-constraint checks (`UnknownNode`, `AsymmetryViolation`, `CycleDetected`, `ForbiddenProperty`).
- **Low-memory & cross-platform portability (ADR-01, ADR-02).** Target ~10–30 MB RAM across Windows (PowerShell), Linux (Arch/Ubuntu), macOS, and Android/Termux. Prefer flat `Vec` storage with lazy filtering over eager adjacency hash maps unless profiling proves otherwise.
- **Privacy & license hygiene (ADR-11, ADR-14).** The project is licensed under **AGPL-3.0-or-later**. Never vendor non-commercial (CC-BY-NC, etc.) dictionaries or datasets. Keep public-facing site/template code cleanly separated from private, locally encrypted love-map data.

## 2. Repository Structure

```text
love-mapping-software/
├── DESIGN_DECISIONS.md          # Append-only ADR log (ADR-01, ADR-02, ...)
├── README.md                    # Story, mechanism, setup, and workflow
├── lovemap.lua                  # Neovim 0.11+ LSP config, highlights & Telescope pickers
├── commands/init_workspace.ps1
└── prose-kg/                    # Cargo workspace (Rust edition 2024)
    ├── bacon.toml               # Release-mode check/nostd/test/clippy/install jobs
    ├── packs/                   # Curated, Git-friendly TOML packs & lexicons
    ├── sample_file.md           # Live Neovim dogfooding scratchpad
    └── crates/
        ├── kg-core/             # #![no_std] + alloc core (model, matcher, validate, common_words, std-gated pack)
        ├── kg-lsp/              # Thin stdio LSP adapter for Neovim
        └── kg-cli/              # CLI for pack validation and batch workflows
```

## 3. Coding Style & Engineering Conventions

### Rust (`prose-kg/`)
- **Directory modules (ADR-07):** Prefer `<module>/mod.rs` (e.g., `hover/mod.rs`, `code_actions/mod.rs`, `validate/mod.rs`) over flat `.rs` files.
- **Thin `main.rs` (ADR-08):** Keep `kg-lsp/src/main.rs` as a readable entry point and top-level loop. Route LSP dispatch through `message_handling/mod.rs` (`match_notification`, `match_request`) and isolate each capability in its own submodule.
- **`no_std` discipline in `kg-core` (ADR-01):**
  - Keep `#![cfg_attr(not(feature = "std"), no_std)]` and `extern crate alloc;`.
  - Use `alloc` collections (`Vec`, `BTreeMap`, `BTreeSet`, `VecDeque`) for deterministic behavior.
  - Gate `std`-only code (such as `toml` parsing in `pack/mod.rs`) behind `#[cfg(feature = "std")]`.
- **Workspace dependencies:** Declare shared crate versions in `prose-kg/Cargo.toml` under `[workspace.dependencies]` and inherit via `*.workspace = true` (including `version`, `edition`, `license`).
- **Control flow & types:** Prefer enums (`EdgeKind`, `Direction`, `ValidationError`) and shallow `let ... else` guard clauses over deep nesting or trait-object hierarchies. Use `pub(crate)` for internal cross-module helpers in `kg-lsp`.
- **Comments:** Keep comments short, direct, and purpose-first (`/// for hover`, `/// for syntax highlighting`). Preserve existing comments unless the code they describe changes.
- **No placeholders or elided code (HARD RULE):** Never replace existing implementation code with placeholder comments (e.g., `// existing ...`). Every edit must leave the full implementation intact and compiling.
- **Tests:** Put unit tests in inline `#[cfg(test)] mod tests` with realistic, domain-grounded assertions (e.g., reactor safety constraints or prose bridge matching) rather than trivial stubs.

### Neovim / Lua (`lovemap.lua`)
- **Defensive setup (ADR-06):** Use Neovim 0.11+ `vim.lsp.config` / `vim.lsp.enable`, wrapped in `pcall`, guarded by `vim.fn.executable('kg-lsp') == 1`, with `vim.schedule` inside `on_exit` so LSP crashes never break the editor.
- **Graceful UI fallback:** Keep Telescope pickers compact and always fall back cleanly to `vim.ui.select` when Telescope is unavailable.
- **Colorscheme resilience:** Re-apply `@lsp.type.kg*` highlight groups on `ColorScheme` autocmds.

### Line Endings (`.gitattributes`)
- Default to **LF** everywhere; keep **CRLF** for `*.ps1` scripts.

## 4. LSP, Lexicon & UX Invariants

Check `DESIGN_DECISIONS.md` before changing editor UX or pack formats. Key invariants:

- **Three-bucket lexicon (ADR-14):** Prose words live across three editable TOML files under `packs/`:
  1. `packs/personal.toml` (and domain packs like `packs/gen4_sample.toml`) — `[[nodes]]` and `[[edges]]`
  2. `packs/predicates_en.toml` — connector verbs / relational cues
  3. `packs/common_words.toml` — pronouns and stop words
  - Any code iterating `packs/*.toml` (`load_packs`, `definitions::index_pack_locations`, TOML mutation helpers in `code_actions`) must respect schema boundaries and not treat `predicates_en.toml` or `common_words.toml` as node/edge packs.
- **Semantic highlighting (ADR-13):** Highlight nouns/subjects (`kgNoun`), properties (`kgProperty`), verbs/connectors (`kgVerb`), and common words (`kgCommon`). Do **not** syntax-highlight full connections to avoid clutter.
- **Live hot-reload:** Any `workspace/executeCommand` that mutates `packs/*.toml` must immediately reload `State` (`pack`, `symbols`, `predicates`, `common_words`, `pack_index`), republish diagnostics for the active buffer, and send `workspace/semanticTokens/refresh`.
- **Connection rule (ADR-13):** Connections (`[[edges]]`) may only be created between known nodes.
- **Client/server payload contract:** Whenever adding or changing a `kg.*Prompt` command in `code_actions/mod.rs`, verify every caller passes all fields expected by `lovemap.lua` (e.g., `nodes`, `kinds`, `doc_uri`).

## 5. Verification Gates

Run these from `prose-kg/` before considering a Rust change done:

```bash
# 1. Verify kg-core stays strictly no_std + alloc
cargo check -p kg-core --no-default-features

# 2. Run all unit tests
cargo test --workspace

# 3. Check warnings and lints
cargo clippy --workspace --all-targets

# 4. (Optional, matches bacon.toml) Release check + local binary install for Neovim testing
cargo test --workspace --release
cargo install --path crates/kg-lsp
```

Report which checks ran and their results. Do not claim Neovim UI behavior is verified unless it was actually exercised.

## 6. Documentation & Git Workflow

- **ADRs (`DESIGN_DECISIONS.md`):** When making a non-trivial architectural, schema, or UX decision, append a new numbered `## ADR-NN:` entry with a `YYYY-MM-DD HH:MM SGT (UTC+08:00)` timestamp, Decision, and Rationale.
- **Small, verifiable commits:** Keep commits focused on one logical change (matching the existing iterative style).
- **Conservative git writes:** Do not push directly to `main`, force-push, or open/close GitHub issues/PRs without explicit instruction from the maintainer. Work on a feature branch (or `develop` if adopted) and confirm before pushing.

## 7. Issue Tracking (GitHub Issues)

- **Source of truth:** Track bugs, enhancements, and follow-up tasks in GitHub Issues using `gh issue` rather than ad-hoc markdown TODO lists.
- **Check before starting:** Run `gh issue list --state open` to avoid duplicates and catch existing design notes (e.g., `#1`).
- **Progress & closures:** Reference issue numbers in commits/PRs (`Refs #N`), comment progress on in-progress issues when helpful, and **propose** closing issues rather than closing them unprompted.
- **Confirm public writes:** Do not create, edit, comment on, or close GitHub issues unless the maintainer asked for that action.

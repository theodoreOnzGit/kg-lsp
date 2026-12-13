# prose-kg — Architecture & Design Decisions

- **Author:** Theodore Ong (`theodoreOnzGit`)
- **Project:** `prose-kg` (Deterministic Tension–Release Knowledge-Graph LSP)
- **Date & Timestamp:** 2026-12-13 08:24 SGT (UTC+08:00)
- **License:** `AGPL-3.0-or-later`

## ADR-01: Hexagonal `no_std` Core with Thin Adapters
- **Decision:** Keep `kg-core` pure Rust with `#![cfg_attr(not(feature = "std"), no_std)]` and `extern crate alloc;`, gating `toml` parsing behind the `std` feature so `--no-default-features` builds cleanly.
- **Adapters:** Expose thin `std` adapters on top of `kg-core`:
  - `kg-lsp`: stdio LSP server (`lsp-server 0.7`, `lsp-types 0.97`) for Neovim.
  - `kg-cli`: validation, batch checks, and export.
  - `kg-mcp`: optional MCP adapter for LLM integration (deferred beyond v1).
- **Rationale:** Deterministic-first behavior, low memory footprint (~10–30 MB RAM), and portability across Windows (PowerShell), Arch Linux, macOS, and Android/Termux.

## ADR-02: Lazy Edge Filtering Over Eager Adjacency Lists
- **Decision:** Store edges in a flat `Vec<Edge>` and filter dynamically on demand rather than maintaining eager `out_adj`/`in_adj` hash maps.
- **Rationale:** Avoids heap bloat on low-RAM devices while staying fast for curated domain packs.

## ADR-03: Tension–Release Ontology & Negative Constraints
- **Decision:** Model knowledge around an Engelbart-style Intelligence Amplification **Tension–Release** framework:
  - **Stage edges** (structural/static relationships)
  - **Tension edges** (`HasRisk`, `CausedBy`, `Contradicts`, `ForbidsProperty`)
  - **Release edges** (`PreventedBy`, `SolvedBy`, `SupportedBy`, `CounteredBy`)
- **Citations:** Every `Edge` supports typed `citation: Option<Citation>` (`source_id`, `page`, `line`, `quote`).
- **Validation (`validate/mod.rs`):** Enforce four negative constraints:
  1. `UnknownNode` (referential integrity)
  2. `AsymmetryViolation`
  3. `CycleDetected`
  4. `ForbiddenProperty` (including `DisjointWith` and inheritance over `Contains`/`PartOf`/`KindOf`, e.g., `FLiBe → Contains → Beryllium → Toxic ⊥ Food`)

## ADR-04: Curated Namespaced TOML Packs & Narrative Trajectories
- **Decision:** Layer small, human-curated, namespaced `.toml` domain packs (`packs/*.toml`, starting with `packs/gen4_sample.toml`) beneath a writable `personal.toml`.
- **Preferences:** Pair human-readable `PREFERENCES.md` with confirmed `preferences.toml` weights and terminology.
- **Narratives:** Represent outputs as human-authored `Narrative` trajectories (`Vec<NarrativeStep>` referencing verified `EdgeId`s) for deterministic export to outlines/slides or grounded prose prompts.

## ADR-05: Deterministic Multi-Target & Predicate Matching
- **Decision:** Implement `matcher/mod.rs` using `aho-corasick` for both:
  - `SymbolTable`: maps aliases to multiple candidate node IDs (e.g., `"salt" -> Vec<String>`).
  - `PredicateTable`: matches `cues`, `reverse_cues`, and negation patterns declared in TOML.
- **Rationale:** Fast, predictable, zero-LLM-dependency matching suitable for real-time editor diagnostics.

## ADR-06: Defensive Neovim 0.11+ Integration & Editor UX
- **Decision:** Register `kg-lsp` via `vim.lsp.config('kg_lsp', ...)` wrapped in `pcall`, guarded by `vim.fn.executable('kg-lsp') == 1`, with an `on_exit` handler wrapped in `vim.schedule`.
- **UX Workflow:**
  - Implemented: `K` hover cards and `Hint` diagnostics (`PublishDiagnostics`) for unconfirmed nodes/edges.
  - Planned next: `gd` / `Ctrl-O` navigation into `packs/*.toml` and `Citation.line`, plus `codeAction` to confirm edges in a KG buffer via `:w`.
- **Rationale:** Ensures Neovim stays usable and recovers gracefully if `kg-lsp` fails to compile, crashes, or isn't on `PATH`.

## ADR-07: Workspace Structure & Engineering Conventions
- **Layout:** Cargo workspace (Rust edition `2024`) with `crates/{kg-core, kg-lsp, kg-cli}`, `packs/`, and `.github/workflows/`.
- **Module Style:** Prefer directory modules (`<module>/mod.rs`, e.g., `validate/mod.rs`, `matcher/mod.rs`) over flat `.rs` files.
- **Dev Tooling:**
  - `bacon.toml` configured for live background jobs (`check`, `nostd`, `test`, `clippy` using `--release --color always`).
  - `.gitattributes` enforcing LF by default (`* text=auto eol=lf`) and CRLF for PowerShell scripts (`*.ps1 text eol=crlf`).

# love-mapping-software (`prose-kg`) — Architecture & Design Decisions

- **Author:** Theodore Ong (`theodoreOnzGit`)
- **Repository:** `love-mapping-software` (powered by `prose-kg`, Deterministic Tension–Release Knowledge-Graph LSP)
- **Created:** 2026-12-13 08:24 SGT (UTC+08:00)
- **Last Updated:** 2026-12-13 13:55 SGT (UTC+08:00)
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
- **Decision:** Register `kg-lsp` via `vim.lsp.config('kg_lsp', ...)` (`root_markers = { 'packs', '.git' }`) wrapped in `pcall`, guarded by `vim.fn.executable('kg-lsp') == 1`, with an `on_exit` handler wrapped in `vim.schedule`.
- **UX Workflow:**
  - Implemented: `K` hover cards (nodes, verbs, and connections), `Hint` diagnostics (`PublishDiagnostics`) for unconfirmed edges, `<leader>ca` code actions confirming edges into `packs/personal.toml`, and `gd` / `Ctrl-O` navigation into `packs/*.toml`.
- **Rationale:** Ensures Neovim stays usable and recovers gracefully if `kg-lsp` fails to compile, crashes, or isn't on `PATH`.

## ADR-07: Workspace Structure & Engineering Conventions
- **Layout:** Cargo workspace (Rust edition `2024`) with `crates/{kg-core, kg-lsp, kg-cli}`, `packs/`, and `.github/workflows/`.
- **Module Style:** Prefer directory modules (`<module>/mod.rs`, e.g., `validate/mod.rs`, `matcher/mod.rs`) over flat `.rs` files.
- **Dev Tooling:**
  - `.gitattributes` enforcing LF by default (`* text=auto eol=lf`) and CRLF for PowerShell scripts (`*.ps1 text eol=crlf`).

## ADR-08: Modular `kg-lsp`, Connector `gd`, Verb+Connection Hover & `cargo watch`
- **Timestamp:** 2026-12-13 11:25 SGT (UTC+08:00)
- **Module Split:** Decomposed `crates/kg-lsp/src/` into `code_actions/mod.rs`, `definitions/mod.rs`, `hover/mod.rs`, and `message_handling/mod.rs` (first-layer `match_notification` and `match_request` dispatch).
- **Connector Navigation & Hover:**
  - `gd` indexes both `[[nodes]]` and `[[edges]]` (`PackIndex`), allowing jumps from connector words directly to the corresponding edge definition in `packs/*.toml` and hot-reloading after `<leader>ca` confirmations.
  - `K` hover on connector words displays two structured sections: (1) **Verb** metadata (Tension–Release phase, asymmetric/acyclic traits, matched cue, direction) followed by (2) **Connection** details (note, `@source_id`, `page`/`line`, verbatim `quote`, or unconfirmed prompt).
- **Watch Workflow:** Switched from `bacon` to `cargo watch -c -x "check --workspace" -s "cargo install --path crates/kg-lsp"` inside `tmux` to avoid nested TUI scroll conflicts.

## ADR-09: `<leader>ca` Knowledge-Graph Construction Menu & Pronoun Policy
- **Timestamp:** 2026-12-13 12:59 SGT (UTC+08:00)
- **Known Nodes:** Pressing `<leader>ca` on an already-known node only offers registering connections (edges).
- **Unknown Words & Phrases:** Pressing `<leader>ca` in Normal mode selects a single word; in Visual mode it selects a multi-word phrase, offering:
  1. Register connection
  2. Add new node (unifying subjects, nouns, people, and adjectives/properties)
  3. Add to existing node (register alias via fuzzy-finder popup)
  *(Exact interactive UX for items 1 and 2 under design.)*
- **Pronouns & Common Words:** Pronouns (`it`, `her`, `his`, `she`, `this`) are not highlighted as undefined-word noise due to dynamic/ambiguous referents, but are recognised as potential bridges that can give rise to candidate connections across sentences.

## ADR-10: Repository Scope (`love-mapping-software`) & Multi-Domain Reuse
- **Timestamp:** 2026-12-13 13:22 SGT (UTC+08:00)
- **Decision:** Renamed the repository to `love-mapping-software`, treating `prose-kg` (`kg-core`, `kg-lsp`, `kg-cli`) as core reusable crates inside the workspace.
- **Scope:** Supports personal love-map / wedding-story prose, family memory preservation, and general technical or logistics planning graphs on the same deterministic `kg-core` engine.

## ADR-11: Two-Tier Tauri GUI, Encrypted Local Storage & Graph-Driven Aesthetic
- **Timestamp:** 2026-12-13 13:54 SGT (UTC+08:00)
- **GUI Framework:** Target **Tauri** (web frontend powered by `kg-core`) so the love-map experience extends beyond Neovim to a couple/family-friendly interface and wedding website.
- **Public vs. Private Split:**
  - **Public-facing wedding / couple site:** Can be stored and hosted via GitHub.
  - **Private marriage / love map:** Entire data storage encrypted and stored locally.
- **Graph-Driven Look & Feel:** Start from a curated set of base templates whose colours, imagery, and feel are dynamically informed by the love-map knowledge graph—specifically:
  - Attached photo albums, including manually highlighted and rotatable couple photos that inform the colour palette and visual theme.
  - The couple's documented dreams, aspirations, and aesthetic preferences.
- **Interactive Story Nodes:** Clicking any node in the GUI opens its corresponding story card with prose, photos, dates, and linked memories.

## ADR-12: Unknown Word/Phrase Mapping & Fuzzy Alias Search
- **Timestamp:** 2026-12-13 15:47 SGT (UTC+08:00)
- **Trigger:** `<leader>ca` on an unknown word (Normal mode) or a highlighted word/phrase (Visual mode).
- **Menu Options:**
  1. **Map to an existing word (add alias for node):** Opens a fuzzy finder searchable across existing node titles, definitions/summaries, and existing aliases.
  2. **Map to a new word (new node):** Creates a new node entry in the knowledge graph.

## ADR-13: Mixed-Selection Menu, Known-Word Connection Constraint & Semantic Highlighting
- **Timestamp:** 2026-12-13 15:47 SGT (UTC+08:00)
- **Mixed Selection:** Highlighting a set of both known and unknown words presents a choice to either **define words/phrases** or **add connections**.
- **Connection Rule:** Connections can **only** be added between **known words**.
- **Syntax Highlighting (LSP Semantic Tokens):**
  - Highlight known words, aliases, and verbs/connectors directly in the editor.
  - **No** syntax highlighting for full connections, to avoid excessive visual clutter.
  - **Colour Scheme (dark / light terminal pairs):**
    - Known words / properties: Warm Orange (`#E5A95C` / `#B35900`)
    - Nouns / people / subjects: Soft Green (`#98C379` / `#2E6F40`)
    - Verbs / connectors: Soft Blue (`#7AA2F7` / `#2563EB`)

## ADR-14: Self-Curating Three-Bucket Lexicon & Live Bucket Shifting
- **Timestamp:** 2026-12-13 16:49 SGT (UTC+08:00)
- **Decision:** Manage all prose classification across three editable, Git-tracked TOML files under `packs/`, bootstrapped organically from real writing via `<leader>ca` rather than relying on heavy external dictionaries (e.g., WordNet or NonCommercial lexicons):
  1. **`packs/personal.toml`** — Domain/personal nodes, aliases, and edges (`@lsp.type.kgNoun` Soft Green / `@lsp.type.kgProperty` Warm Orange).
  2. **`packs/predicates_en.toml`** — Connector verbs and relational cues mapped to `EdgeKind` + direction (`@lsp.type.kgVerb` Soft Blue).
  3. **`packs/common_words.toml`** — Pronouns and stop words (`@lsp.type.kgCommon` Muted Grey), seeded once from `kg-core` defaults so any built-in word (e.g., `"because"`, `"from"`) can be edited or removed directly without a separate denylist.
- **`<leader>ca` Menu & Bucket Shifting:**
  - **Unmapped word/phrase:** `1. Map to existing word (alias)`, `2. Map to new word (node)`, `3. Map to connector verb (predicate cue)`, `4. Add to common words`.
  - **Common word (Grey):** `Shift to connector verb`, `Remove from common words`, or promote to a node/alias.
  - **Connector verb (Blue):** `Shift to common word` or `Remove connector cue`.
  - **Known node/alias (Green/Orange):** `Add connection`, `Remove alias`, `Deregister node (and its edges)`.
- **Rationale:** Keeps the runtime footprint deterministic and lightweight (~10–30 MB RAM), preserves AGPLv3 commercial compatibility with clean original data provenance, and lets the user reclassify words in place with immediate hot-reload and semantic-token refresh.

## ADR-15: Social-Feed Memory Capture UX & LSP-Style Graph Linking
- **Timestamp:** 2026-12-14 08:15 SGT (UTC+08:00)
- **Decision:** Provide an effortless, Instagram/Facebook-style upload and browsing experience in the Tauri frontend as the primary day-to-day way to capture memories, complementing Neovim (`kg-lsp`) for deep-prose authoring:
  - **Flexible post types:** Support text-only posts (quotes, reflections, milestones), single-photo/carousel posts, and full photo albums, plus two-person comments on the same memory card and date-driven views (Life Events / "On This Day").
  - **Per-post visibility toggle:** Each post carries a **Private** (encrypted local love map) vs. **Public** (GitHub-hosted wedding/couple site) flag, driving the ADR-11 two-tier split.
  - **Zero-friction time, place & setting:** Never block posting on metadata forms. Auto-fill time and place from photo EXIF (or sensible defaults / rough dates like `"Mar 2025"`), offer optional one-tap pills for setting/people, and allow lazy enrichment later when revisiting the memory.
  - **Composer layout & LSP-style linking (no dragging during capture):**
    1. **Post text**
    2. **Multimedia** (photos / album)
    3. **Link to love map:** A **fuzzy search bar** paired with **at most 3 deterministic suggestions** underneath:
       - **Search bar blank:** `kg-core` autofills up to 3 placement/link suggestions deterministically from the post text (`SymbolTable` / `PredicateTable` matches and EXIF proximity).
       - **Typing in search bar:** The same 3 slots switch to live fuzzy search across existing node titles, aliases, and summaries (consistent with ADR-12).
       - One tap attaches the link (`[[edges]]`) without exposing raw TOML.
  - **Capture vs. Curate separation:** Nodes are **not** manually dragged onto the map while creating a post; visual node dragging and spatial rearrangement belong strictly to **retrospective curation** in the Map/Graph view.
- **Rationale:** Combines Facebook/Instagram-level capture ease for non-technical partners with `kg-core`'s deterministic LSP-style suggestions, ensuring rich time/place/graph structure accumulates naturally without slowing down memory creation.

## ADR-16: Four-Stage Prose-to-Graph Pipeline (Stateless Prose → Paragraph Mini-Graph → Local Prose Graph → Global Merge)
- **Timestamp:** 2026-12-15 08:20 SGT (UTC+08:00)
- **Decision:** Avoid brittle sub-sentence byte-offset sidecars on live text. Instead, structure prose-to-knowledge-graph construction as an explicit four-stage pipeline (analogous to Git's working tree → staging → local commit → merge):
  1. **Live Prose (Stateless Draft):** While drafting or editing, `kg-lsp` computes syntax highlighting, hover, and hints purely on the fly from `packs/*.toml` and the current buffer. Rewriting or restructuring sentences never breaks stored anchors.
  2. **Paragraph Mini-Graph (Explicit Checkpoint):** When a paragraph is ready, processing it deterministically proposes a small, self-contained **mini-graph** representing that paragraph's ideas, entities, and Tension–Release edges (including statement-level ideas so higher-order links like `Idea A ──then──> Idea B` can be expressed using stable IDs).
  3. **Local Prose Graph (Document-Level Merge):** Paragraph mini-graphs are merged locally into a **prose/document-level graph**, connecting ideas across paragraphs within that note, essay, or story while keeping drafts, hypotheticals, and context-local references (e.g., `"that"`, `"this"`) isolated from the global graph.
  4. **Explicit Global Merge:** Only upon explicit user review/approval does the vetted local prose graph (or selected nodes/edges) merge into the bigger **Global Love Map / `packs/*.toml`**, anchored by stable IDs and optional source citations.
- **Rationale:** Natural prose does not map cleanly to rigid code ASTs; keeping live editing stateless prevents text-drift breakage, while staging through Paragraph Mini-Graphs and a Local Prose Graph preserves multi-level Tension–Release structure without polluting the global knowledge graph.

## ADR-17: Three-Thread Hexagonal Client–Server Architecture (Tauri-First, Swappable `egui` / Web / Android)
- **Timestamp:** 2026-12-15 18:17 SGT (UTC+08:00)
- **Decision:** Structure the application around a strict hexagonal architecture with three dedicated threads separating the LSP backend from the frontend client:
  - **Backend (1 thread):** The `kg-lsp` / `kg-core` server runs on its own dedicated thread.
  - **Frontend Client (2 threads):**
    1. **Data / Client Worker Thread:** Handles data management, processing, and calling the LSP server.
    2. **UI Thread:** Dedicated exclusively to rendering and user interaction.
  - **Implementation Stack:** Pure Rust across core, backend, and frontend logic, with minimal JavaScript glue only where required for web-native / WebView interop.
  - **Swappable Frontends (Tauri first):** Keep the UI layer behind a thin adapter so the frontend can be swapped between **Tauri** and **`egui`**, prioritizing **Tauri** first.
  - **Android Packaging:** Wrap the Rust core/app with a thin **Kotlin** wrapper to produce an Android APK.
- **Rationale:** Isolating UI rendering from data processing and LSP calls keeps the interface responsive on low-RAM devices, preserves pure-Rust portability across desktop, web, and Android, and avoids coupling domain logic to a single GUI framework.

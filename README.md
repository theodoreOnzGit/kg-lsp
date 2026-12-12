# prose-kg

A low-memory, deterministic-first **Tension–Release Knowledge-Graph LSP** written in Rust.

- **`kg-core`**: `#![no_std]` + `alloc` graph model, `aho-corasick` symbol & predicate matcher, and negative-constraint validator (`Asymmetric`, `NoCycles`, `ForbidsProperty`).
- **`kg-lsp`**: Featherweight stdio Language Server for Neovim (hover cards, unconfirmed-edge linter hints, go-to-definition).
- **`kg-cli`**: CLI for validating curated `.toml` packs and batch workflows.
- **`packs/`**: Human-curated, Git-friendly `.toml` knowledge packs.

## Prerequisites

- Rust toolchain (`rustup` / `cargo`, edition 2024)
- Neovim 0.11+ (built-in `vim.lsp.config`)
- Optional: `bacon` (`cargo install --locked bacon`) for live background checks

## Build & Install

### Windows (PowerShell)

```powershell
cargo install --path crates/kg-lsp
where.exe kg-lsp
# Expected: C:\Users\<you>\.cargo\bin\kg-lsp.exe
```

### Linux (Arch, Ubuntu, etc)
```bash
cargo install --path crates/kg-lsp
which kg-lsp
# Expected: ~/.cargo/bin/kg-lsp
```


### MacOS 

```zsh
cargo install --path crates/kg-lsp
which kg-lsp
# Expected: ~/.cargo/bin/kg-lsp
```

### Android (Termux)

```bash
pkg install rust neovim
cargo install --path crates/kg-lsp
which kg-lsp
```

## Neovim Configuration

Add the following to your Neovim init.lua:

Windows: $env:LOCALAPPDATA\nvim\init.lua
Linux / macOS / Termux: ~/.config/nvim/init.lua

```lua
vim.lsp.config('kg_lsp', {
  cmd = { 'kg-lsp' },
  filetypes = { 'markdown', 'typst', 'tex', 'text' },
  root_markers = { 'packs', '.git' },
})
vim.lsp.enable('kg_lsp')
```


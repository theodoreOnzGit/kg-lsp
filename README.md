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
Of course, neovim can be nasty if the config doesn't setup properly,
for a nicer config which is safer from errors, like if the binary is not 
installed, or something else prevents it from loading properly.

```lua
local ok, err = pcall(function()
  -- 1. Skip cleanly on older Neovim versions without vim.lsp.config
  if not (vim.lsp and vim.lsp.config and vim.lsp.enable) then
    return
  end

  -- 2. Skip cleanly if kg-lsp isn't built/installed on this machine yet
  if vim.fn.executable('kg-lsp') ~= 1 then
    return
  end

  vim.lsp.config('kg_lsp', {
    cmd = { 'kg-lsp' },
    filetypes = { 'markdown', 'typst', 'tex', 'text' },
    root_markers = { 'packs', '.git' },
    -- 3. Recover gracefully if the binary crashes or exits unexpectedly
    on_exit = function(code, _signal, _client_id)
      if code ~= 0 and code ~= 143 then
        vim.schedule(function()
          vim.notify(
            ('kg-lsp exited with code %d (check :LspLog)'):format(code),
            vim.log.levels.WARN
          )
        end)
      end
    end,
  })

  vim.lsp.enable('kg_lsp')
end)

if not ok then
  vim.notify('kg-lsp setup skipped: ' .. tostring(err), vim.log.levels.WARN)
end
```

To check what is loaded, in the vim command line 

``` 
lua vim.cmd.edit(vim.lsp.log.get_filename())
```

# Cargo watch workflow 

```bash
cargo watch -c -x "check --workspace" -s "cargo install --path crates/kg-lsp"
```

# License 
AGPL-v3 or Later

# Story 

So you see, I am looking forward to getting married soon. And my girlfriend 
and I were just going through a marriage preparation course by TOUCH 
where we were encouraged to make a love map. What is a love map?

A love map is a map of significant events, eg. when did we first start liking 
each other, when did we have good memories together, when did we quarrel 
and forgive each other. How did we overcome a tough situation together 
and see the faithfulness of God? All of these things are important 
memories to remember and treasure as a couple. Moreover, when family comes,
i don't think we want to forget our loved ones also, by this i mean the 
growing up years of our kids.

While frontier LLMs are powerful, i'm not one for throwing our entire love story 
to LLMs to make this for us. I want to have a hand in crafting these love 
maps, to add a personal touch. But maybe without the boilerplate part of 
having to match this event happened when, and what does it mean to us.
I want an easier way of doing this. This is why I started this love mapping 
software. As an engineer and scientist, I wanted a Knowledge-Graph engine 
to power this entire software to make love mapping an easy affair, 
free of frontier LLMs as far as possible, and as close to the experience of 
having Language Server Protocols like Rust Analyzer. I'm a diehard rust fan 
so i'm doing this in Rust. Vibe coding with my own Gemini subscription.

So that's what it is

# Mechanism 

So a love map, it is basically a mindmap of memories. We can classify those 
memories by themes and such. Like what we like to eat, favourite memories 
and dates, movies, life goals and so on. Programatically, these are best 
represented by graphs. However, we are very used to writing text rather 
than organising the text into graphs. Therein lies the gap. What I hope 
to do is to create graphs from plain text, without using frontier LLMs.

The program will propose the connections based on your text input, and then 
you craft your love graph. The first step is doing this via text in terminal,
via Neovim. Once this is perfected, one can add in weblinks (also text) and 
multimedia. This can be YouTube links, which is easier or uploading pdfs, 
jpg files and so on. Hopefully, we move on from terminal to a full Graphical 
User Interface where you can type in a memory, attach a photo, and the program 
takes care of the rest, giving you a memory within your love map, which you 
can easily access as a couple or as a family.

Programatically, it works like Language Server Protocol, it brings in 
the data necessary to "autocomplete" your love map as you type text. 
I hope that it makes love mapping a more fun activity that we can do as a 
couple.

# Presentation 

So graphs are the backend, but what is the frontend? Basically, we are taking 
the information from the graph, and letting us do CRUD (Create Read Update Delete)
via a GUI. And this GUI better look good! The GUI can be a webpage, or local 
desktop app. Or even an Android or iOS app. Writing the backend in Rust 
(no_std + alloc) makes it as platform agnostic as possible to maximise 
portability.

What should the frontend look like? I'm still stewing on it now, but will 
get back to it later.

# prose-kg, powering the love mapping software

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

local function set_kg_highlights()
  vim.api.nvim_set_hl(0, '@lsp.type.kgNoun',     { fg = '#98C379' }) -- Soft Green
  vim.api.nvim_set_hl(0, '@lsp.type.kgProperty', { fg = '#E5A95C' }) -- Warm Orange
  vim.api.nvim_set_hl(0, '@lsp.type.kgVerb',     { fg = '#7AA2F7' }) -- Soft Blue
end

set_kg_highlights()
vim.api.nvim_create_autocmd('ColorScheme', { callback = set_kg_highlights })
local function format_kg_node(item)
  local aliases = (item.aliases and #item.aliases > 0)
    and (' [' .. table.concat(item.aliases, ', ') .. ']')
    or ''
  local summary = (item.summary and item.summary ~= '')
    and (' — ' .. item.summary)
    or ''
  return ('%s%s%s'):format(item.title, aliases, summary)
end

-- 1. Fuzzy-pick existing node to attach an alias (ADR-12)
vim.lsp.commands['kg.addAliasPrompt'] = function(command, ctx)
  local arg = command.arguments and command.arguments[1]
  if not arg or not arg.nodes then return end

  vim.ui.select(arg.nodes, {
    prompt = ('Map "%s" as alias to:'):format(arg.alias),
    format_item = format_kg_node,
  }, function(choice)
    if not choice then return end
    local client = vim.lsp.get_client_by_id(ctx.client_id)
    if client then
      client:exec_cmd({
        title = 'Add alias',
        command = 'kg.addAlias',
        arguments = { { node_id = choice.id, alias = arg.alias, doc_uri = arg.doc_uri } },
      }, { bufnr = ctx.bufnr })
    end
  end)
end

-- 2. Fuzzy-pick target known node + EdgeKind to add a connection (ADR-13)
vim.lsp.commands['kg.addConnectionPrompt'] = function(command, ctx)
  local arg = command.arguments and command.arguments[1]
  if not arg or not arg.nodes then return end

  local kinds = {
    'relates_to', 'has_property', 'uses', 'contains', 'part_of', 'kind_of',
    'caused_by', 'has_risk', 'contradicts', 'disjoint_with', 'forbids_property',
    'supported_by', 'countered_by', 'prevented_by', 'solved_by',
  }

  vim.ui.select(arg.nodes, {
    prompt = ('Connect "%s" to:'):format(arg.from_title),
    format_item = format_kg_node,
  }, function(target)
    if not target then return end
    vim.ui.select(kinds, { prompt = 'Relationship kind:' }, function(kind)
      if not kind then return end
      local client = vim.lsp.get_client_by_id(ctx.client_id)
      if client then
        client:exec_cmd({
          title = 'Confirm edge',
          command = 'kg.confirmEdge',
          arguments = { { from = arg.from_id, to = target.id, kind = kind, doc_uri = arg.doc_uri } },
        }, { bufnr = ctx.bufnr })
      end
    end)
  end)
end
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

local function set_kg_highlights()
  vim.api.nvim_set_hl(0, '@lsp.type.kgNoun',     { fg = '#98C379' }) -- Soft Green
  vim.api.nvim_set_hl(0, '@lsp.type.kgProperty', { fg = '#E5A95C' }) -- Warm Orange
  vim.api.nvim_set_hl(0, '@lsp.type.kgVerb',     { fg = '#7AA2F7' }) -- Soft Blue
end

set_kg_highlights()
vim.api.nvim_create_autocmd('ColorScheme', { callback = set_kg_highlights })

local function format_kg_node(item)
  local aliases = (item.aliases and #item.aliases > 0)
    and (' [' .. table.concat(item.aliases, ', ') .. ']')
    or ''
  local summary = (item.summary and item.summary ~= '')
    and (' — ' .. item.summary)
    or ''
  return ('%s%s%s'):format(item.title, aliases, summary)
end

-- 1. Fuzzy-pick existing node to attach an alias (ADR-12)
vim.lsp.commands['kg.addAliasPrompt'] = function(command, ctx)
  local arg = command.arguments and command.arguments[1]
  if not arg or not arg.nodes then return end

  vim.ui.select(arg.nodes, {
    prompt = ('Map "%s" as alias to:'):format(arg.alias),
    format_item = format_kg_node,
  }, function(choice)
    if not choice then return end
    local client = vim.lsp.get_client_by_id(ctx.client_id)
    if client then
      client:exec_cmd({
        title = 'Add alias',
        command = 'kg.addAlias',
        arguments = { { node_id = choice.id, alias = arg.alias, doc_uri = arg.doc_uri } },
      }, { bufnr = ctx.bufnr })
    end
  end)
end

-- 2. Fuzzy-pick target known node + EdgeKind to add a connection (ADR-13)
vim.lsp.commands['kg.addConnectionPrompt'] = function(command, ctx)
  local arg = command.arguments and command.arguments[1]
  if not arg or not arg.nodes then return end

  local kinds = {
    'relates_to', 'has_property', 'uses', 'contains', 'part_of', 'kind_of',
    'caused_by', 'has_risk', 'contradicts', 'disjoint_with', 'forbids_property',
    'supported_by', 'countered_by', 'prevented_by', 'solved_by',
  }

  vim.ui.select(arg.nodes, {
    prompt = ('Connect "%s" to:'):format(arg.from_title),
    format_item = format_kg_node,
  }, function(target)
    if not target then return end
    vim.ui.select(kinds, { prompt = 'Relationship kind:' }, function(kind)
      if not kind then return end
      local client = vim.lsp.get_client_by_id(ctx.client_id)
      if client then
        client:exec_cmd({
          title = 'Confirm edge',
          command = 'kg.confirmEdge',
          arguments = { { from = arg.from_id, to = target.id, kind = kind, doc_uri = arg.doc_uri } },
        }, { bufnr = ctx.bufnr })
      end
    end)
  end)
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

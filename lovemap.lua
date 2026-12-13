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
  vim.api.nvim_set_hl(0, '@lsp.type.kgCommon',   { fg = '#5C6370' }) -- Muted Grey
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

local function exec_kg_command(ctx, command, payload)
  local client = vim.lsp.get_client_by_id(ctx.client_id)
  if not client then return end
  client:request('workspace/executeCommand', {
    command = command,
    arguments = { payload },
  }, nil, ctx.bufnr)
end

-- Compact ~5-row Telescope fuzzy dropdown, falling back to vim.ui.select
local function kg_select(items, opts, on_choice)
  local ok, pickers = pcall(require, 'telescope.pickers')
  if not ok then
    return vim.ui.select(items, opts, on_choice)
  end

  local finders = require('telescope.finders')
  local conf = require('telescope.config').values
  local actions = require('telescope.actions')
  local action_state = require('telescope.actions.state')
  local dropdown = require('telescope.themes').get_dropdown({
    prompt_title = opts.prompt or '',
    layout_config = { height = 9, width = 0.6 },
  })

  pickers.new(dropdown, {
    finder = finders.new_table({
      results = items,
      entry_maker = function(item)
        local text = opts.format_item and opts.format_item(item) or tostring(item)
        return { value = item, display = text, ordinal = text }
      end,
    }),
    sorter = conf.generic_sorter(dropdown),
    attach_mappings = function(bufnr)
      actions.select_default:replace(function()
        local sel = action_state.get_selected_entry()
        actions.close(bufnr)
        if sel then on_choice(sel.value) end
      end)
      return true
    end,
  }):find()
end

-- 1. Fuzzy-pick existing node to attach an alias (ADR-12)
vim.lsp.commands['kg.addAliasPrompt'] = function(cmd, ctx)
  local arg = cmd.arguments and cmd.arguments[1]
  if not arg or not arg.nodes then return end

  kg_select(arg.nodes, {
    prompt = ('Map "%s" as alias to:'):format(arg.alias),
    format_item = format_kg_node,
  }, function(choice)
    if not choice then return end
    exec_kg_command(ctx, 'kg.addAlias', {
      node_id = choice.id,
      alias = arg.alias,
      doc_uri = arg.doc_uri,
    })
  end)
end

-- 2. Prompt for custom summary when adding a new word
vim.lsp.commands['kg.addNodePrompt'] = function(cmd, ctx)
  local arg = cmd.arguments and cmd.arguments[1]
  if not arg then return end

  vim.ui.input({ prompt = 'Summary for "' .. arg.word .. '" (Enter to skip): ' }, function(summary)
    if summary == nil then return end
    exec_kg_command(ctx, 'kg.addNode', {
      word = arg.word,
      summary = summary,
      doc_uri = arg.doc_uri,
    })
  end)
end

-- 3. Fuzzy-pick target known node + EdgeKind to add a connection (ADR-13)
vim.lsp.commands['kg.addConnectionPrompt'] = function(cmd, ctx)
  local payload = cmd.arguments and cmd.arguments[1]
  if not payload or not payload.nodes then return end

  kg_select(payload.nodes, {
    prompt = ('Connect "%s" to:'):format(payload.from_title),
    format_item = format_kg_node,
  }, function(target)
    if not target then return end

    kg_select(payload.kinds or {}, {
      prompt = ('Kind (%s -> %s):'):format(payload.from_title, target.title),
      format_item = function(k) return k.label end,
    }, function(chosen_kind)
      if not chosen_kind then return end
      exec_kg_command(ctx, 'kg.confirmEdge', {
        from = payload.from_id,
        to = target.id,
        kind = chosen_kind.value,
        doc_uri = payload.doc_uri,
      })
    end)
  end)
end

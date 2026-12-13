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


local function exec_kg_command(ctx, command, arguments)
  local client = vim.lsp.get_client_by_id(ctx.client_id)
  if not client then return end
  client:request('workspace/executeCommand', {
    command = command,
    arguments = arguments,
  }, nil, ctx.bufnr)
end

-- Prompt for custom summary when adding a new word
vim.lsp.commands['kg.addNodePrompt'] = function(cmd, ctx)
  local arg = cmd.arguments and cmd.arguments[1]
  if not arg then return end
  vim.ui.input({ prompt = 'Summary for "' .. arg.word .. '" (Enter to skip): ' }, function(summary)
    if summary == nil then return end
    local client = vim.lsp.get_client_by_id(ctx.client_id)
    if not client then return end
    client:request('workspace/executeCommand', {
      command = 'kg.addNode',
      arguments = { { word = arg.word, summary = summary, doc_uri = arg.doc_uri } },
    }, nil, ctx.bufnr)
  end)
end

-- Fuzzy-pick EdgeKind (and from/to if >2 known words were selected)
vim.lsp.commands['kg.addConnectionPrompt'] = function(cmd, ctx)
  local payload = cmd.arguments and cmd.arguments[1]
  if not payload then return end

  local nodes = payload.nodes or {}
  local kinds = payload.kinds or {}

  vim.ui.select(nodes, {
    prompt = 'Connect "' .. payload.from_title .. '" to:',
    format_item = function(n)
      local extra = (n.summary and n.summary ~= '') and (' — ' .. n.summary) or ''
      return n.title .. extra
    end,
  }, function(target)
    if not target then return end

    vim.ui.select(kinds, {
      prompt = string.format('Kind (%s -> %s):', payload.from_title, target.title),
      format_item = function(k) return k.label end,
    }, function(chosen_kind)
      if not chosen_kind then return end
      local client = vim.lsp.get_client_by_id(ctx.client_id)
      if not client then return end
      client:request('workspace/executeCommand', {
        command = 'kg.confirmEdge',
        arguments = { {
          from = payload.from_id,
          to = target.id,
          kind = chosen_kind.value,
          doc_uri = payload.doc_uri,
        } },
      }, nil, ctx.bufnr)
    end)
  end)
end

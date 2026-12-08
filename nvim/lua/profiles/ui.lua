-- nvim/lua/profiles/ui.lua
-- Minimal, mouse-friendly floating Profile Picker modal.
-- Supports left-click toggling, clickable action buttons, scroll, and keyboard nav.

local M = {}

local meta = {
  python = { icon = "", desc = "pyright · ruff · venv" },
  rust = { icon = "", desc = "rustaceanvim · crates · rustfmt" },
  c = { icon = "", desc = "clangd · clang-format" },
  cpp = { icon = "", desc = "clangd · clang-format" },
  java = { icon = "", desc = "jdtls · organize/extract" },
}

---@param profiles table
function M.open(profiles)
  local available = profiles.available
  local selected = {}
  local saved_map = {}
  for _, name in ipairs(profiles.active_list()) do
    selected[name] = true
  end
  for _, name in ipairs(profiles.saved_list()) do
    saved_map[name] = true
  end

  local row_start = 4 -- 1-indexed line where first profile starts
  local footer_line = row_start + #available + 1
  local width = 52
  local height = footer_line + 1

  local buf = vim.api.nvim_create_buf(false, true)
  vim.bo[buf].bufhidden = "wipe"
  vim.bo[buf].buftype = "nofile"
  vim.bo[buf].filetype = "dotfield_profile"

  local ui = vim.api.nvim_list_uis()[1]
  local ui_height = ui and ui.height or vim.o.lines
  local ui_width = ui and ui.width or vim.o.columns
  local row = math.max(1, math.floor((ui_height - height) / 2))
  local col = math.max(1, math.floor((ui_width - width) / 2))

  local win = vim.api.nvim_open_win(buf, true, {
    relative = "editor",
    width = width,
    height = height,
    row = row,
    col = col,
    style = "minimal",
    border = "rounded",
    title = " Language Profiles ",
    title_pos = "center",
  })

  vim.wo[win].cursorline = true
  vim.wo[win].wrap = false

  local buttons = {
    { label = "[ Apply ]", action = "apply" },
    { label = "[ Save ]", action = "save" },
    { label = "[ Sync ]", action = "sync" },
    { label = "[ Reset ]", action = "reset" },
    { label = "[ Close ]", action = "close" },
  }
  local button_spans = {}

  local ns = vim.api.nvim_create_namespace("DotfieldProfileUI")

  local function render()
    local active_names = profiles.active_list()
    local status = #active_names == 0 and "general" or table.concat(active_names, ", ")
    local lines = {
      "  Active: " .. status,
      "  " .. string.rep("─", width - 4),
      "",
    }

    for _, name in ipairs(available) do
      local info = meta[name] or { icon = "", desc = "" }
      local check = selected[name] and "[x]" or "[ ]"
      local tags = {}
      if profiles.is_active(name) then
        table.insert(tags, "loaded")
      end
      if saved_map[name] then
        table.insert(tags, "saved")
      end
      local tag_str = #tags > 0 and (" (" .. table.concat(tags, ",") .. ")") or ""
      local line = string.format("  %s %s  %-7s %s%s", check, info.icon, name, info.desc, tag_str)
      table.insert(lines, line)
    end

    table.insert(lines, "")

    -- Build centered/clean footer button row and track byte spans for mouse clicks
    local footer = "  "
    button_spans = {}
    for i, btn in ipairs(buttons) do
      if i > 1 then
        footer = footer .. " "
      end
      local start_col = #footer
      footer = footer .. btn.label
      local end_col = #footer
      table.insert(button_spans, { start_col = start_col, end_col = end_col, action = btn.action })
    end
    table.insert(lines, footer)

    vim.bo[buf].modifiable = true
    vim.api.nvim_buf_set_lines(buf, 0, -1, false, lines)
    vim.bo[buf].modifiable = false

    vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1)
    vim.api.nvim_buf_add_highlight(buf, ns, "Comment", 0, 0, -1)
    vim.api.nvim_buf_add_highlight(buf, ns, "FloatBorder", 1, 0, -1)
    for i, name in ipairs(available) do
      local lnum = row_start + i - 2
      local hl = selected[name] and "Function" or "Normal"
      vim.api.nvim_buf_add_highlight(buf, ns, hl, lnum, 2, 5)
    end
    for _, span in ipairs(button_spans) do
      local hl = span.action == "apply" and "String" or (span.action == "reset" and "DiagnosticWarn" or "Special")
      vim.api.nvim_buf_add_highlight(buf, ns, hl, footer_line - 1, span.start_col, span.end_col)
    end
  end

  local function close_modal()
    if vim.api.nvim_win_is_valid(win) then
      vim.api.nvim_win_close(win, true)
    end
  end

  local function chosen_list()
    local out = {}
    for _, name in ipairs(available) do
      if selected[name] then
        table.insert(out, name)
      end
    end
    return out
  end

  local function run_action(action)
    if action == "apply" then
      local list = chosen_list()
      close_modal()
      if #list > 0 then
        profiles.activate(list)
      else
        vim.notify("General mode active (no language profiles selected).", vim.log.levels.INFO)
      end
    elseif action == "save" then
      local list = chosen_list()
      if #list == 0 then
        vim.notify("Select at least one profile before saving.", vim.log.levels.WARN)
        return
      end
      profiles.activate(list, { silent = true })
      profiles.save(list)
      saved_map = {}
      for _, name in ipairs(list) do
        saved_map[name] = true
      end
      render()
    elseif action == "sync" then
      local list = chosen_list()
      if #list > 0 then
        profiles.activate(list, { silent = true })
      end
      close_modal()
      profiles.sync_tools()
    elseif action == "reset" then
      close_modal()
      profiles.reset()
    elseif action == "close" then
      close_modal()
    end
  end

  local function toggle_at_line(lnum)
    local idx = lnum - row_start + 1
    local name = available[idx]
    if name then
      selected[name] = not selected[name]
      render()
    end
  end

  render()
  vim.api.nvim_win_set_cursor(win, { row_start, 2 })

  local map = function(lhs, fn)
    vim.keymap.set("n", lhs, fn, { buffer = buf, silent = true, nowait = true })
  end

  map("q", close_modal)
  map("<Esc>", close_modal)
  map("<CR>", function()
    run_action("apply")
  end)
  map("<Space>", function()
    toggle_at_line(vim.api.nvim_win_get_cursor(win)[1])
  end)
  map("s", function()
    run_action("save")
  end)
  map("S", function()
    run_action("sync")
  end)
  map("r", function()
    run_action("reset")
  end)

  map("j", function()
    local cur = vim.api.nvim_win_get_cursor(win)[1]
    local next_row = math.min(row_start + #available - 1, cur + 1)
    vim.api.nvim_win_set_cursor(win, { math.max(row_start, next_row), 2 })
  end)
  map("k", function()
    local cur = vim.api.nvim_win_get_cursor(win)[1]
    local prev_row = math.max(row_start, cur - 1)
    vim.api.nvim_win_set_cursor(win, { prev_row, 2 })
  end)

  -- Mouse support: click profile row to toggle, or click footer buttons directly
  map("<LeftMouse>", function()
    local pos = vim.fn.getmousepos()
    if pos.winid ~= win then
      close_modal()
      return
    end
    if pos.line >= row_start and pos.line < row_start + #available then
      vim.api.nvim_win_set_cursor(win, { pos.line, 2 })
      toggle_at_line(pos.line)
    elseif pos.line == footer_line then
      local col0 = pos.column - 1
      for _, span in ipairs(button_spans) do
        if col0 >= span.start_col and col0 < span.end_col then
          run_action(span.action)
          return
        end
      end
    end
  end)
end

return M

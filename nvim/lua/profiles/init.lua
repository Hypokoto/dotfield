-- nvim/lua/profiles/init.lua
-- Modular Neovim language profile manager.
-- Plain `nvim` starts in General mode; profiles are activated on demand via
-- NVIM_PROFILE, .nvim-profile, saved per-project state, or :Profile.

local M = {}

M.available = { "python", "rust", "c", "cpp", "java" }
M._active = {}
M._active_order = {}
M._ft_autocmds = {}
M._formatters = {}

local state_file = vim.fn.stdpath("state") .. "/profiles.json"

---@param name string
---@return table|nil
local function load_profile_def(name)
  local ok, mod = pcall(require, "profiles." .. name)
  if ok and type(mod) == "table" then
    return mod
  end
  return nil
end

---@return table<string, string[]>
local function read_state()
  local f = io.open(state_file, "r")
  if not f then
    return {}
  end
  local raw = f:read("*a")
  f:close()
  if not raw or raw == "" then
    return {}
  end
  local ok, decoded = pcall(vim.json.decode, raw)
  if ok and type(decoded) == "table" then
    return decoded
  end
  return {}
end

---@param data table<string, string[]>
local function write_state(data)
  vim.fn.mkdir(vim.fn.fnamemodify(state_file, ":h"), "p")
  local f = assert(io.open(state_file, "w"))
  f:write(vim.json.encode(data))
  f:close()
end

---@param raw string
---@return string[]
local function parse_names(raw)
  local out = {}
  local seen = {}
  for token in raw:gmatch("[^,%s]+") do
    local name = token:lower()
    if vim.tbl_contains(M.available, name) and not seen[name] then
      seen[name] = true
      table.insert(out, name)
    end
  end
  return out
end

---@return string[]
function M.resolve_startup()
  local env = vim.env.NVIM_PROFILE
  if env and env ~= "" then
    return parse_names(env)
  end

  local cwd = vim.uv.cwd() or vim.fn.getcwd()
  local dotfile = cwd .. "/.nvim-profile"
  local f = io.open(dotfile, "r")
  if f then
    local content = f:read("*a")
    f:close()
    local parsed = parse_names(content or "")
    if #parsed > 0 then
      return parsed
    end
  end

  local state = read_state()
  if type(state[cwd]) == "table" and #state[cwd] > 0 then
    return state[cwd]
  end

  return {}
end

---@return table[]
function M.plugin_specs()
  local specs = {}
  for _, name in ipairs(M.available) do
    local def = load_profile_def(name)
    if def and type(def.plugins) == "table" then
      for _, spec in ipairs(def.plugins) do
        local copy = vim.deepcopy(spec)
        copy.lazy = true
        table.insert(specs, copy)
      end
    end
  end
  return specs
end

---@param name string
---@return boolean
function M.is_active(name)
  return M._active[name] == true
end

---@return string[]
function M.active_list()
  return vim.deepcopy(M._active_order)
end

---@return string
function M.statusline()
  if #M._active_order == 0 then
    return " [general] "
  end
  return " [" .. table.concat(M._active_order, ",") .. "] "
end

---@return table<string, string[]>
function M.formatters_by_ft()
  return M._formatters
end

---@param def table
local function apply_formatters(def)
  if type(def.formatters_by_ft) ~= "table" then
    return
  end
  for ft, fmts in pairs(def.formatters_by_ft) do
    M._formatters[ft] = fmts
  end
  local ok, conform = pcall(require, "conform")
  if ok and type(conform.formatters_by_ft) == "table" then
    for ft, fmts in pairs(def.formatters_by_ft) do
      conform.formatters_by_ft[ft] = fmts
    end
  end
end

---@param def table
local function register_keymaps(def)
  if type(def.on_attach) ~= "function" or type(def.filetypes) ~= "table" then
    return
  end
  if M._ft_autocmds[def.name] then
    return
  end
  local group = vim.api.nvim_create_augroup("DotfieldProfile_" .. def.name, { clear = true })
  M._ft_autocmds[def.name] = vim.api.nvim_create_autocmd("FileType", {
    group = group,
    pattern = def.filetypes,
    callback = function(ev)
      def.on_attach(ev.buf, ev.match)
    end,
  })
end

---@param def table
local function refresh_open_buffers(def)
  if type(def.filetypes) ~= "table" then
    return
  end
  for _, buf in ipairs(vim.api.nvim_list_bufs()) do
    if vim.api.nvim_buf_is_loaded(buf) then
      local ft = vim.bo[buf].filetype
      if vim.tbl_contains(def.filetypes, ft) then
        if type(def.on_attach) == "function" then
          def.on_attach(buf, ft)
        end
        vim.api.nvim_exec_autocmds("FileType", { buffer = buf, modeline = false })
      end
    end
  end
end

---@param names string|string[]
---@param opts? { silent?: boolean }
function M.activate(names, opts)
  opts = opts or {}
  local list = type(names) == "string" and parse_names(names) or names
  local newly_activated = {}

  for _, name in ipairs(list) do
    if not M._active[name] then
      local def = load_profile_def(name)
      if def then
        M._active[name] = true
        table.insert(M._active_order, name)

        if type(def.plugin_names) == "table" and #def.plugin_names > 0 then
          pcall(function()
            require("lazy").load({ plugins = def.plugin_names })
          end)
        end

        apply_formatters(def)

        if type(def.lsp) == "function" then
          def.lsp()
        end

        register_keymaps(def)
        refresh_open_buffers(def)
        table.insert(newly_activated, name)
      end
    end
  end

  if #newly_activated > 0 and not opts.silent then
    vim.notify("Activated profile(s): " .. table.concat(newly_activated, ", "), vim.log.levels.INFO)
  end
end

function M.sync_tools()
  local mason_pkgs = {}
  local ts_parsers = {}

  for _, name in ipairs(M._active_order) do
    local def = load_profile_def(name)
    if def then
      for _, pkg in ipairs(def.mason or {}) do
        table.insert(mason_pkgs, pkg)
      end
      for _, parser in ipairs(def.treesitter or {}) do
        table.insert(ts_parsers, parser)
      end
    end
  end

  if #mason_pkgs > 0 then
    local ok, registry = pcall(require, "mason-registry")
    if ok then
      registry.refresh(function()
        for _, pkg_name in ipairs(mason_pkgs) do
          local ok_pkg, pkg = pcall(registry.get_package, pkg_name)
          if ok_pkg and not pkg:is_installed() then
            pkg:install()
          end
        end
      end)
    end
  end

  if #ts_parsers > 0 then
    pcall(function()
      vim.cmd("TSInstall " .. table.concat(ts_parsers, " "))
    end)
  end

  if #mason_pkgs == 0 and #ts_parsers == 0 then
    vim.notify("No active language profiles to sync.", vim.log.levels.INFO)
  else
    vim.notify("Syncing tools for: " .. table.concat(M._active_order, ", "), vim.log.levels.INFO)
  end
end

---@return string[]
function M.saved_list()
  local cwd = vim.uv.cwd() or vim.fn.getcwd()
  local state = read_state()
  if type(state[cwd]) == "table" then
    return vim.deepcopy(state[cwd])
  end
  return {}
end

---@param names? string|string[]
function M.save(names)
  local cwd = vim.uv.cwd() or vim.fn.getcwd()
  local to_save = names and (type(names) == "string" and parse_names(names) or names) or M.active_list()
  if #to_save == 0 then
    vim.notify("No active profile to save. Pass profile name(s) or activate one first.", vim.log.levels.WARN)
    return
  end
  local state = read_state()
  state[cwd] = to_save
  write_state(state)
  vim.notify("Saved profile(s) for " .. cwd .. ": " .. table.concat(to_save, ", "), vim.log.levels.INFO)
end

function M.reset()
  local cwd = vim.uv.cwd() or vim.fn.getcwd()
  local state = read_state()
  if state[cwd] then
    state[cwd] = nil
    write_state(state)
  end
  vim.notify("Cleared saved profile for " .. cwd .. ". Restart nvim to return to General mode.", vim.log.levels.INFO)
end

function M.pick()
  require("profiles.ui").open(M)
end

function M.setup()
  _G.DotfieldProfileClick = function()
    M.pick()
  end

  local startup = M.resolve_startup()
  if #startup > 0 then
    M.activate(startup, { silent = true })
  end

  vim.api.nvim_create_user_command("Profile", function(args)
    if args.args == "" then
      M.pick()
    else
      M.activate(args.args)
    end
  end, {
    nargs = "*",
    complete = function()
      return M.available
    end,
    desc = "Activate one or more language profiles",
  })

  vim.api.nvim_create_user_command("ProfileSave", function(args)
    M.save(args.args ~= "" and args.args or nil)
  end, {
    nargs = "*",
    complete = function()
      return M.available
    end,
    desc = "Save language profile(s) for current directory",
  })

  vim.api.nvim_create_user_command("ProfileReset", function()
    M.reset()
  end, { desc = "Clear saved profile for current directory" })

  vim.api.nvim_create_user_command("ProfileSync", function()
    M.sync_tools()
  end, { desc = "Install Mason tools & Treesitter parsers for active profiles" })
end

return M

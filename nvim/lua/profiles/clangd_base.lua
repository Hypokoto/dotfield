-- nvim/lua/profiles/clangd_base.lua
-- Shared clangd + clangd_extensions setup for C and C++ profiles.

local M = {}
local configured = false

M.plugins = {
  { "p00f/clangd_extensions.nvim", lazy = true },
}

M.plugin_names = { "clangd_extensions.nvim" }

function M.setup_lsp()
  if configured then
    return
  end
  configured = true

  vim.lsp.config("clangd", {
    cmd = {
      "clangd",
      "--background-index",
      "--clang-tidy",
      "--header-insertion=iwyu",
      "--completion-style=detailed",
      "--function-arg-placeholders",
      "--fallback-style=llvm",
    },
    init_options = {
      usePlaceholders = true,
      completeUnimported = true,
      clangdFileStatus = true,
    },
  })
  vim.lsp.enable("clangd")
end

---@param buf integer
function M.on_attach(buf)
  local map = require("profiles.keymaps").buf_map
  map(buf, "<leader>lh", "<cmd>ClangdSwitchSourceHeader<CR>", "Switch source/header")
  map(buf, "<leader>lt", "<cmd>ClangdTypeHierarchy<CR>", "Type hierarchy")
  map(buf, "<leader>lm", "<cmd>ClangdMemoryUsage<CR>", "Memory usage")
  map(buf, "<leader>la", "<cmd>ClangdAST<CR>", "Show AST")
end

return M

-- nvim/lua/profiles/c.lua
local base = require("profiles.clangd_base")

return {
  name = "c",
  label = "C",
  filetypes = { "c" },
  plugins = base.plugins,
  plugin_names = base.plugin_names,
  mason = { "clangd", "clang-format" },
  treesitter = { "c" },
  formatters_by_ft = {
    c = { "clang-format" },
  },
  lsp = base.setup_lsp,
  on_attach = base.on_attach,
}

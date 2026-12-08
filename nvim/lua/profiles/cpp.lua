-- nvim/lua/profiles/cpp.lua
local base = require("profiles.clangd_base")

return {
  name = "cpp",
  label = "C++",
  filetypes = { "cpp" },
  plugins = base.plugins,
  plugin_names = base.plugin_names,
  mason = { "clangd", "clang-format" },
  treesitter = { "cpp" },
  formatters_by_ft = {
    cpp = { "clang-format" },
  },
  lsp = base.setup_lsp,
  on_attach = base.on_attach,
}

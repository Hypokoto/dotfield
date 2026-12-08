-- nvim/lua/menus/dotfield.lua
-- Minimal mouse-friendly right-click context menu for nvzone/menu.

return {
  {
    name = "  Language Profile...",
    cmd = function()
      require("profiles").pick()
    end,
    rtxt = ":Profile",
  },

  { name = "separator" },

  {
    name = "󰉼  Format Buffer",
    cmd = function()
      local ok, conform = pcall(require, "conform")
      if ok then
        conform.format({ lsp_fallback = true })
      else
        vim.lsp.buf.format()
      end
    end,
    rtxt = "<leader>fm",
  },

  {
    name = "󰌵  Code Actions",
    cmd = vim.lsp.buf.code_action,
    rtxt = "<leader>ca",
  },

  {
    name = "  LSP Actions",
    hl = "Exblue",
    items = "lsp",
  },

  { name = "separator" },

  {
    name = "󰙅  Toggle Explorer",
    cmd = function()
      require("nvim-tree.api").tree.toggle({ focus = true })
    end,
    rtxt = "<leader>e",
  },

  {
    name = "  Toggle Terminal",
    cmd = function()
      require("nvchad.term").toggle({ pos = "float", id = "floatTerm" })
    end,
    rtxt = "<C-`>",
  },

  { name = "separator" },

  {
    name = "󰤼  Split Right",
    cmd = "vsplit",
  },

  {
    name = "󰅖  Close Buffer",
    hl = "ExRed",
    cmd = function()
      require("nvchad.tabufline").close_buffer()
    end,
    rtxt = "<leader>x",
  },
}

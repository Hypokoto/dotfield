-- nvim/lua/profiles/python.lua
return {
  name = "python",
  label = "Python",
  filetypes = { "python" },
  plugins = {
    {
      "linux-cultist/venv-selector.nvim",
      lazy = true,
      dependencies = { "nvim-telescope/telescope.nvim" },
      opts = {},
    },
  },
  plugin_names = { "venv-selector.nvim" },
  mason = { "pyright", "ruff" },
  treesitter = { "python" },
  formatters_by_ft = {
    python = { "ruff_format" },
  },
  lsp = function()
    vim.lsp.config("pyright", {
      settings = {
        python = {
          analysis = {
            typeCheckingMode = "basic",
            autoSearchPaths = true,
            useLibraryCodeForTypes = true,
          },
        },
      },
    })
    vim.lsp.enable("pyright")
  end,
  on_attach = function(buf)
    local map = require("profiles.keymaps").buf_map
    map(buf, "<leader>lv", "<cmd>VenvSelect<CR>", "Select Python venv")
    map(buf, "<leader>lr", function()
      vim.cmd("split | terminal python3 " .. vim.fn.shellescape(vim.api.nvim_buf_get_name(buf)))
    end, "Run Python file")
    map(buf, "<leader>lt", "<cmd>split | terminal pytest<CR>", "Run pytest")
  end,
}

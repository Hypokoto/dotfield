-- nvim/lua/profiles/rust.lua
return {
  name = "rust",
  label = "Rust",
  filetypes = { "rust" },
  plugins = {
    {
      "mrcjkb/rustaceanvim",
      version = "^5",
      lazy = true,
    },
    {
      "saecki/crates.nvim",
      lazy = true,
      opts = {},
    },
  },
  plugin_names = { "rustaceanvim", "crates.nvim" },
  mason = { "rust-analyzer", "codelldb" },
  treesitter = { "rust" },
  formatters_by_ft = {
    rust = { "rustfmt" },
  },
  lsp = function()
    -- rustaceanvim manages rust-analyzer directly; avoid dual-start via nvim-lspconfig
    vim.g.rustaceanvim = {
      server = {
        default_settings = {
          ["rust-analyzer"] = {
            cargo = { allFeatures = true, buildScripts = { enable = true } },
            checkOnSave = { command = "clippy", extraArgs = { "--no-deps" } },
            procMacro = { enable = true },
            diagnostics = { enable = true, experimental = { enable = true } },
            workspace = { symbol = { search = { scope = "workspace_and_dependencies" } } },
          },
        },
      },
    }
  end,
  on_attach = function(buf)
    local map = require("profiles.keymaps").buf_map
    map(buf, "<leader>lr", "<cmd>RustLsp runnables<CR>", "Rust runnables")
    map(buf, "<leader>lt", "<cmd>RustLsp testables<CR>", "Rust testables")
    map(buf, "<leader>lm", "<cmd>RustLsp expandMacro<CR>", "Expand macro")
    map(buf, "<leader>la", "<cmd>RustLsp codeAction<CR>", "Rust code action")
    map(buf, "<leader>lc", function()
      require("crates").show_popup()
    end, "Crates popup")
  end,
}

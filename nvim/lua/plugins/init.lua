-- lua/plugins/init.lua
local ascii_header = {
  "                                    ",
  "                                    ",
  "                                    ",
  "    ⣴⣶⣤⡤⠦⣤⣀⣤⠆      ⣈⣭⣿⣶⣿⣦⣼⣆          ",
  "    ⠉⠻⢿⣿⠿⣿⣿⣶⣦⠤⠄⡠⢾⣿⣿⡿⠋⠉⠉⠻⣿⣿⡛⣦        ",
  "          ⠈⢿⣿⣟⠦ ⣾⣿⣿⣷    ⠻⠿⢿⣿⣧⣄     ",
  "            ⣸⣿⣿⢧ ⢻⠻⣿⣿⣷⣄⣀⠄⠢⣀⡀⠈⠙⠿⠄    ",
  "            ⢠⣿⣿⣿⠈    ⣻⣿⣿⣿⣿⣿⣿⣿⣛⣳⣤⣀⣀   ",
  "    ⢠⣧⣶⣥⡤⢄ ⣸⣿⣿⠘   ⢀⣴⣿⣿⡿⠛⣿⣿⣧⠈⢿⠿⠟⠛⠻⠿⠄  ",
  "  ⣰⣿⣿⠛⠻⣿⣿⡦⢹⣿⣷   ⢊⣿⣿⡏   ⢸⣿⣿⡇ ⢀⣠⣄⣾⠄   ",
  " ⣠⣿⠿⠛ ⢀⣿⣿⣷⠘⢿⣿⣦⡀ ⢸⢿⣿⣿⣄ ⣸⣿⣿⡇⣪⣿⡿⠿⣿⣷⡄  ",
  " ⠙⠃   ⣼⣿⡟  ⠈⠻⣿⣿⣦⣌⡇⠻⣿⣿⣷⣿⣿⣿ ⣿⣿⡇ ⠛⠻⢷⣄ ",
  "       ⢻⣿⣿⣄   ⠈⠻⣿⣿⣿⣷⣿⣿⣿⣿⣿⡟ ⠫⢿⣿⡆     ",
  "        ⠻⣿⣿⣿⣿⣶⣶⣾⣿⣿⣿⣿⣿⣿⣿⣿⡟⢀⣀⣤⣾⡿⠃     ",
  "                                    ",
}

return {
  -- ==========================================================
  -- Dashboard & Notifier — snacks.nvim (Minimal UI)
  -- ==========================================================
  {
    "folke/snacks.nvim",
    priority = 1000,
    lazy = false,
    opts = {
      animate = { enabled = false },
      notifier = {
        enabled = true,
        style = "compact",
      },
      dashboard = {
        enabled = true,
        preset = {
          header = table.concat(ascii_header, "\n"),
          keys = {
            { icon = " ", key = "f", desc = "Find File", action = ":lua Snacks.dashboard.pick('files')" },
            { icon = " ", key = "n", desc = "New File", action = ":ene | startinsert" },
            { icon = " ", key = "g", desc = "Find Text", action = ":lua Snacks.dashboard.pick('live_grep')" },
            { icon = " ", key = "p", desc = "Language Profile", action = ":Profile" },
            { icon = "󰒲 ", key = "l", desc = "Lazy", action = ":Lazy" },
            { icon = " ", key = "q", desc = "Quit", action = ":qa" },
          },
        },
        sections = {
          { section = "header", hl = "MinimalDashboardHeader", padding = 1 },
          function()
            local ok, profiles = pcall(require, "profiles")
            local label = ok and profiles.statusline():gsub("^%s+", ""):gsub("%s+$", "") or "[general]"
            return {
              text = { { "Profile " .. label, hl = "Comment" } },
              align = "center",
              padding = 1,
            }
          end,
          { section = "keys", gap = 1, padding = 1 },
          { section = "startup", hl = "MinimalDashboardFooter" },
        },
      },
    },
  },

  -- ==========================================================
  -- Mason — General-only base; language tools are synced per
  -- active profile via :ProfileSync.
  -- ==========================================================
  {
    "williamboman/mason.nvim",
    opts = {
      ensure_installed = {},
    },
    opts_extend = { "ensure_installed" },
  },

  -- ==========================================================
  -- nvim-lspconfig — General NvChad defaults only.
  -- Language servers are enabled per-profile in lua/profiles/.
  -- ==========================================================
  {
    "neovim/nvim-lspconfig",
    config = function()
      require "nvchad.configs.lspconfig"
      require "configs.lspconfig"
    end,
  },

  -- ==========================================================
  -- Treesitter — General core parsers only.
  -- Language parsers are installed per-profile via :ProfileSync.
  -- ==========================================================
  {
    "nvim-treesitter/nvim-treesitter",
    opts = {
      ensure_installed = {
        "lua",
        "vim",
        "vimdoc",
        "markdown",
        "markdown_inline",
      },
    },
    opts_extend = { "ensure_installed" },
  },

  -- ==========================================================
  -- File tree — minimal right sidebar, <leader>e preserved.
  -- ==========================================================
  {
    "nvim-tree/nvim-tree.lua",
    opts = {
      view = {
        side = "right",
        width = 30,
      },
      renderer = {
        root_folder_label = false,
        indent_markers = { enable = false },
      },
    },
  },

  {
    "nvchad/ui",
    opts = {
      tabufline = {
        lazyload = false,
        -- Force the offset rendering to align with the right sidebar
        modules = {
          -- This overrides NvChad's default left-leaning layout
          offset = { position = "right" }
        }
      }
    }
  },

  -- ==========================================================
  -- Markdown rendering — inline buffer rendering for headings,
  -- code blocks, checkboxes, and tables. Uses treesitter
  -- markdown parser. Toggled with <leader>mp.
  -- ==========================================================
  {
    "MeanderingProgrammer/render-markdown.nvim",
    ft = { "markdown" },
    opts = {
      code = {
        border = "thin",
        width = "block",
        left_pad = 1,
        right_pad = 1,
      },
      checkbox = {
        enabled = true,
      },
      sign = {
        enabled = false,
      },
      warn = true,
    },
    dependencies = { "nvim-treesitter/nvim-treesitter" },
  },

  -- ==========================================================
  -- agentic.nvim — AI chat interface for Neovim (ACP)
  -- ==========================================================
  {
    "carlos-algms/agentic.nvim",
    opts = {
      provider = "antigravity-acp",
      acp_providers = {
        ["antigravity-acp"] = {
          name = "Antigravity",
          command = "antigravity-acp",
          env = {
            AGY_BIN = "/usr/sbin/agy",
          },
        },
      },
    },
    keys = {
      {
        "<C-\\>",
        function() require("agentic").toggle() end,
        mode = { "n", "v", "i" },
        desc = "Toggle Agentic Chat"
      },
      {
        "<C-'>",
        function() require("agentic").add_selection_or_file_to_context() end,
        mode = { "n", "v" },
        desc = "Add file or selection to Agentic to Context"
      },
      {
        "<C-,>",
        function() require("agentic").new_session() end,
        mode = { "n", "v", "i" },
        desc = "New Agentic Session"
      },
      {
        "<A-i>r",
        function()
            require("agentic").restore_session()
        end,
        desc = "Agentic Restore session",
        silent = true,
        mode = { "n", "v", "i" },
      },
      {
        "<leader>ad",
        function()
            require("agentic").add_current_line_diagnostics()
        end,
        desc = "Add current line diagnostic to Agentic",
        mode = { "n" },
      },
      {
        "<leader>aD",
        function()
            require("agentic").add_buffer_diagnostics()
        end,
        desc = "Add all buffer diagnostics to Agentic",
        mode = { "n" },
      },
    },
  },

  -- ==========================================================
  -- Right-click Menu (nvzone/menu)
  -- ==========================================================
  {
    "nvzone/volt",
    lazy = true,
  },
  {
    "nvzone/menu",
    lazy = true,
  },

  -- ==========================================================
  -- Dropbar — VS Code style breadcrumbs
  -- ==========================================================
  {
    "Bekaboo/dropbar.nvim",
    event = "BufReadPre",
    dependencies = {
      "nvim-tree/nvim-web-devicons",
    },
  },
}

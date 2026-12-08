-- nvim/lua/profiles/java.lua
return {
  name = "java",
  label = "Java",
  filetypes = { "java" },
  plugins = {
    { "mfussenegger/nvim-jdtls", lazy = true },
  },
  plugin_names = { "nvim-jdtls" },
  mason = { "jdtls" },
  treesitter = { "java" },
  on_attach = function(buf)
    local map = require("profiles.keymaps").buf_map
    map(buf, "<leader>lo", function()
      require("jdtls").organize_imports()
    end, "Organize imports")
    map(buf, "<leader>lv", function()
      require("jdtls").extract_variable()
    end, "Extract variable")
    map(buf, "<leader>lm", function()
      require("jdtls").extract_method()
    end, "Extract method")
  end,
}

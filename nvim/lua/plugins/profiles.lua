-- nvim/lua/plugins/profiles.lua
-- Registers all language profile plugins as lazy=true so lazy.nvim tracks them
-- in lazy-lock.json without loading any of them in General mode.

return require("profiles").plugin_specs()

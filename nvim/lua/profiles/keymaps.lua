-- nvim/lua/profiles/keymaps.lua
-- Shared buffer-local keymap helper for language profiles.
-- All language bindings use <leader>l (Language) or <leader>d (Debug)
-- scoped strictly to matching FileType buffers to prevent conflicts.

local M = {}

---@param buf integer
---@param lhs string
---@param rhs string|function
---@param desc string
---@param mode? string|string[]
function M.buf_map(buf, lhs, rhs, desc, mode)
  vim.keymap.set(mode or "n", lhs, rhs, {
    buffer = buf,
    silent = true,
    desc = desc,
  })
end

return M

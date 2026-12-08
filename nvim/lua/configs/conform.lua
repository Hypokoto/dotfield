local formatters_by_ft = {
  lua = { "stylua" },
}

local ok, profiles = pcall(require, "profiles")
if ok then
  for ft, fmts in pairs(profiles.formatters_by_ft()) do
    formatters_by_ft[ft] = fmts
  end
end

local options = {
  formatters_by_ft = formatters_by_ft,
}

return options

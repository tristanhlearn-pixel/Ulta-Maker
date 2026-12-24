-- Shared code. Load it from any other file with require("<name>").
local M = {}

-- Spreads n points evenly over a disc.
function M.disc(n, radius)
	local out = {}
	for i = 1, n do
		local a, r = i * 2.39996, radius * math.sqrt(i / n)
		table.insert(out, vec3(math.cos(a) * r, 0, math.sin(a) * r))
	end
	return out
end

return M

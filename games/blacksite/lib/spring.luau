-- Damped springs for weapon and camera motion: s:push(v) kicks, s:step(target, dt) settles.
local S = {} S.__index = S
function S.new(stiff, ratio, x) return setmetatable({ x = x or vec3(0, 0, 0), v = vec3(0, 0, 0), k = stiff, c = 2 * math.sqrt(stiff) * (ratio or 0.6) }, S) end
function S:push(v) self.v += v end
function S:step(to, dt)
	-- Small substeps stay stable through slow frames.
	local n = math.max(1, math.ceil(dt / 0.006)) local h = dt / n
	for _ = 1, n do self.v += ((to - self.x) * self.k - self.v * self.c) * h self.x += self.v * h end
	return self.x
end
return S

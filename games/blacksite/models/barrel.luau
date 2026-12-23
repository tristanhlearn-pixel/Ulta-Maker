return { params = { seed = 1, color = "#3f5a66", dent = 0.02 }, masks = true, shape = "cylinder", build = function(p)
	local pr = { { 0, 0 }, { 0.270, 0 }, { 0.286, 0.004 }, { 0.290, 0.016 }, { 0.284, 0.028 }, { 0.284, 0.285 }, { 0.296, 0.300 }, { 0.284, 0.315 }, { 0.284, 0.575 }, { 0.296, 0.590 }, { 0.284, 0.605 }, { 0.284, 0.852 }, { 0.290, 0.864 }, { 0.286, 0.876 }, { 0.274, 0.878 }, { 0.268, 0.862 }, { 0, 0.862 } }
	local g = geo.lathe(pr, { segs = 40, smooth = 40 }):subdivide(1) if p.dent > 0 then local d = rng(p.seed):dir():flat():unit() g:warp(function(v) local q = (v - (d * 0.30 + vec3(0, 0.45, 0))):length() return v - d * p.dent * 3 * math.max(0, 1 - q / 0.30) end) end
	local cap = geo.cylinder(0.032, 0.018, { segs = 18, bevel = 0.003 }):move(vec3(0.17, 0.870, 0.05)) + geo.cylinder(0.018, 0.016, { segs = 14, bevel = 0.003 }):move(vec3(-0.18, 0.870, -0.04)) return (g + cap):mat("painted_steel"):color(p.color)
end }

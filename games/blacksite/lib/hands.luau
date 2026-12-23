-- Gloved hands sculpted in any pose. In the hand's own space fingers point along -Z, the palm faces -Y
-- and a right hand's thumb is at -X. Curls are degrees per joint: {knuckle, middle, tip, spread}.
local M = {}
local function chain(base, yaw, curls, len, rad, roll)
	local q, p, out = quat(vec3(0, yaw, roll or 0)), base, {}
	local pts = { p }
	for i = 1, 3 do
		q = q * quat(vec3(-curls[i], 0, 0))
		local e = p + q * vec3(0, 0, -len[i])
		table.insert(out, sdf.capsule(p, e, rad[i], rad[i + 1]))
		-- A little flesh on the inside of each segment and a hard joint on the outside.
		table.insert(out, sdf.ellipsoid(vec3(rad[i] * 0.92, rad[i] * 0.8, len[i] * 0.42)):rotate(q.euler):move((p + e) * 0.5 + q * vec3(0, -rad[i] * 0.28, 0)))
		p = e
		table.insert(pts, p)
	end
	return sdf.union(out, 0.004), pts, q
end
-- o: { side, pos, rot, index, middle, ring, pinky, thumb = {curl..., yaw=, roll=}, voxel, cuff }
-- Returns meshes {glove, armour, straps} plus the wrist position and direction of the forearm.
function M.build(o)
	local fold = o.curl or { 60, 70, 40 }
	local f = { o.index or fold, o.middle or fold, o.ring or fold, o.pinky or fold }
	local bx = { -0.030, -0.0095, 0.0110, 0.0300 }
	local bz = { -0.052, -0.056, -0.052, -0.043 }
	local ln = { { 0.043, 0.026, 0.020 }, { 0.047, 0.030, 0.021 }, { 0.044, 0.028, 0.021 }, { 0.035, 0.021, 0.018 } }
	local rd = { { 0.0112, 0.0100, 0.0092, 0.0082 }, { 0.0114, 0.0102, 0.0093, 0.0083 }, { 0.0110, 0.0098, 0.0090, 0.0080 }, { 0.0100, 0.0088, 0.0081, 0.0073 } }
	local fingers, tips, knuckles = {}, {}, {}
	for i = 1, 4 do
		local g, pts, q = chain(vec3(bx[i], 0.002 - math.abs(i - 2.2) * 0.002, bz[i]), (2 - i) * -2 + (f[i][4] or 0), f[i], ln[i], rd[i])
		table.insert(fingers, g)
		table.insert(tips, pts)
		-- Stitched ridges over the two lower joints.
		for k = 1, 2 do table.insert(knuckles, sdf.ellipsoid(vec3(rd[i][k] * 0.95, rd[i][k] * 0.55, 0.011)):move(pts[k] + vec3(0, rd[i][k] * 0.78, 0.0))) end
	end
	local t = o.thumb or { 10, 20, 20, yaw = 40, roll = 40 }
	local tg = chain(vec3(-0.030, -0.010, 0.012), t.yaw or 40, t, { 0.044, 0.034, 0.026 }, { 0.0165, 0.0130, 0.0112, 0.0098 }, t.roll or 40)
	local palm = sdf.union({
		sdf.box(0.080, 0.026, 0.088, { round = 0.012 }):move(vec3(0, 0, -0.008)),
		sdf.ellipsoid(vec3(0.021, 0.018, 0.036)):move(vec3(-0.024, -0.010, 0.010)),
		sdf.ellipsoid(vec3(0.016, 0.016, 0.040)):move(vec3(0.028, -0.008, 0.008)),
		sdf.capsule(vec3(0, 0, 0.030), vec3(0, 0.002, 0.075), 0.0295, 0.0290):scale(vec3(1, 0.82, 1)),
	}, 0.016)
	local hand = palm:union(sdf.union(fingers, 0.0025), 0.007):union(tg, 0.013)
	-- Creases where leather folds over the joints.
	hand = hand:roughen({ amp = 0.0011, scale = 0.012, octaves = 3, seed = 5 })
	local v = o.voxel or 0.0021
	local glove = hand:geo({ voxel = v, smooth = 80 }):mat("glove")
	local guard = sdf.union({ sdf.box(0.078, 0.012, 0.024, { round = 0.005 }):rotate(vec3(8, 0, 0)):move(vec3(0, 0.0135, -0.050)) })
	for i = 1, 4 do guard = guard:union(sdf.ellipsoid(vec3(0.0098, 0.0088, 0.0150)):move(vec3(bx[i], 0.0150, bz[i] + 0.001)), 0.003) end
	guard = guard:union(sdf.box(0.046, 0.006, 0.034, { round = 0.0028 }):move(vec3(0, 0.0140, -0.012)), 0.004)
	local armour = guard:geo({ voxel = v * 0.8, smooth = 50 }):mat("polymer"):color("#3a3a38")
	local strap = geo.torus(0.0312, 0.0034, { segs = 40, sides = 8 }):rotate(vec3(90, 0, 0)):scale(vec3(1.02, 0.86, 3.4)):move(vec3(0, 0.001, 0.058)):mat("webbing"):color("#2c2b27")
	local tab = geo.box(0.030, 0.004, 0.020, { bevel = 0.0015 }):move(vec3(0.004, 0.0290, 0.058)):mat("webbing"):color("#26251f")
	local all = geo.merge({ glove, armour, strap, tab })
	if o.side == "L" then all = all:scale(vec3(-1, 1, 1)) end
	all:rotate(o.rot):move(o.pos)
	local q = quat(o.rot)
	local flip = if o.side == "L" then vec3(-1, 1, 1) else vec3(1, 1, 1)
	return all, o.pos + q * (vec3(0, 0.001, 0.066) * flip), q * vec3(0, 0, 1)
end
-- Forearm in a rucked sleeve, from the wrist toward an elbow.
function M.sleeve(wrist, elbow, o)
	o = o or {}
	local d = elbow - wrist
	local len = d:length()
	local s = sdf.capsule(vec3(0, 0, 0), vec3(0, 0, len), 0.0385, 0.0560):union(sdf.torus(0.0345, 0.0058):rotate(vec3(90, 0, 0)):move(vec3(0, 0, 0.004)), 0.010)
	local r = rng(o.seed or 1)
	-- Folds bunch toward the cuff and spiral around the arm.
	for i = 1, 11 do
		local z = 0.022 + (i / 11) ^ 1.25 * len * 0.92
		local rad = lerp(0.039, 0.057, z / len)
		s = s:union(sdf.torus(rad, 0.0034 + r:range(0, 0.0032)):rotate(vec3(90 + r:range(-26, 26), r:range(-24, 24), 0)):move(vec3(r:range(-0.003, 0.003), r:range(-0.003, 0.003), z)), 0.013)
	end
	s = s:subtract(sdf.box(0.3, 0.3, 0.1):move(vec3(0, 0, -0.050)), 0.003):subtract(sdf.cylinder(0.0335, 0.07):rotate(vec3(90, 0, 0)), 0.003):roughen({ amp = 0.0022, scale = 0.030, octaves = 4, seed = o.seed or 1 })
	local g = s:geo({ voxel = o.voxel or 0.0036, smooth = 80 }):uv("box"):mat("camo")
	return g:rotate(lookRotation(-d).euler):move(wrist)
end
return M

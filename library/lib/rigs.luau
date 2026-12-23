-- Skeletons with joint positions in model space. Characters face -Z, so L bones sit at -X.
local rigs = {}

-- 1.8 m tall by default. params: height, bulk (limb thickness).
function rigs.humanoid(p)
	local k = (p.height or 1.8) / 1.8
	local b = (p.bulk or 1) * k
	local out = {}
	local function add(name, parent, x, y, z, radius, tip)
		table.insert(out, { name = name, parent = parent, pos = vec3(x, y, z) * k, radius = radius * b, tip = tip and tip * k })
	end
	add("hips", nil, 0, 0.98, 0, 0.15)
	add("spine", "hips", 0, 1.10, 0.01, 0.145)
	add("chest", "spine", 0, 1.28, 0.02, 0.17, vec3(0, 1.48, 0.01))
	add("neck", "chest", 0, 1.50, 0.02, 0.065)
	add("head", "neck", 0, 1.60, 0, 0.11, vec3(0, 1.78, 0))
	for _, s in { { "L", -1 }, { "R", 1 } } do
		local n, x = s[1], s[2]
		add("shoulder" .. n, "chest", 0.06 * x, 1.44, 0.01, 0.07)
		add("arm" .. n, "shoulder" .. n, 0.19 * x, 1.43, 0.01, 0.058)
		add("forearm" .. n, "arm" .. n, 0.22 * x, 1.15, 0.02, 0.045)
		add("hand" .. n, "forearm" .. n, 0.24 * x, 0.89, 0, 0.045, vec3(0.245 * x, 0.76, -0.01))
		add("thigh" .. n, "hips", 0.095 * x, 0.93, 0, 0.09)
		add("shin" .. n, "thigh" .. n, 0.10 * x, 0.50, -0.01, 0.062)
		add("foot" .. n, "shin" .. n, 0.10 * x, 0.09, 0.02, 0.05, vec3(0.105 * x, 0.03, -0.14))
	end
	return out
end

-- Four legs, tail and head. params: height at the shoulder, length.
function rigs.quadruped(p)
	local h, l = p.height or 0.9, p.length or 1.1
	local out = {}
	local function add(name, parent, x, y, z, r, tip) table.insert(out, { name = name, parent = parent, pos = vec3(x, y * h, z * l), radius = r * h, tip = tip and vec3(tip.x, tip.y * h, tip.z * l) }) end
	add("hips", nil, 0, 0.95, 0.42, 0.19)
	add("spine", "hips", 0, 0.98, 0.05, 0.2)
	add("chest", "spine", 0, 0.95, -0.35, 0.21, vec3(0, 1, -0.5))
	add("neck", "chest", 0, 1.1, -0.52, 0.12)
	add("head", "neck", 0, 1.32, -0.7, 0.12, vec3(0, 1.28, -0.95))
	add("tail1", "hips", 0, 1.0, 0.55, 0.05)
	add("tail2", "tail1", 0, 0.95, 0.75, 0.04)
	add("tail3", "tail2", 0, 0.85, 0.92, 0.03, vec3(0, 0.75, 1.05))
	for _, s in { { "L", -1 }, { "R", 1 } } do
		local x = 0.13 * h * s[2]
		for _, f in { { "front", "chest", -0.38 }, { "back", "hips", 0.42 } } do
			local n = f[1] .. s[1]
			add(n .. "1", f[2], x, 0.82, f[3], 0.1)
			add(n .. "2", n .. "1", x, 0.45, f[3] + (if f[1] == "front" then 0.03 else -0.05), 0.065)
			add(n .. "3", n .. "2", x, 0.14, f[3] + 0.02, 0.05, vec3(x, 0.02, f[3] - 0.05))
		end
	end
	return out
end

-- Bone name -> joint position, for placing geometry.
function rigs.joints(list) local t = {} for _, b in list do t[b.name] = b.pos end return t end
return rigs

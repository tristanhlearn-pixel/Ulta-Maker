-- A sculpted base character: one smooth body skinned automatically, with head, clothes and boots as
-- colours. Copy it into a game and change shapes, or add armour bound to bones with :bone("chest").
local rigs = require("rigs")
return {
	skeleton = "humanoid", shape = "capsule", masks = true,
	params = { height = 1.8, bulk = 1, skin = "#c58c6a", shirt = "#4a5a48", pants = "#3b3a3f", boots = "#231d19", hair = "#2a1c12", vest = "", detail = 0.016 },
	build = function(p)
		local k, b = p.height / 1.8, p.bulk
		local j = rigs.joints(rigs.humanoid({}))
		local function limb(a, c, ra, rc) return sdf.capsule(j[a], j[c], ra * b, rc * b) end
		local torso = sdf.union({
			sdf.ellipsoid(vec3(0.155 * b, 0.13, 0.105 * b)):move(vec3(0, 0.99, 0.01)),
			sdf.ellipsoid(vec3(0.135 * b, 0.15, 0.095 * b)):move(vec3(0, 1.15, 0.005)),
			sdf.ellipsoid(vec3(0.17 * b, 0.17, 0.115 * b)):move(vec3(0, 1.33, 0.01)),
			sdf.capsule(vec3(-0.15 * b, 1.435, 0.012), vec3(0.15 * b, 1.435, 0.012), 0.06 * b),
		}, 0.09)
		local arms, hands, legs, boots = {}, {}, {}, {}
		for _, s in { "L", "R" } do
			local x = if s == "L" then -1 else 1
			table.insert(arms, sdf.union({ sdf.sphere(0.068 * b):move(j["arm" .. s]), limb("arm" .. s, "forearm" .. s, 0.058, 0.044), limb("forearm" .. s, "hand" .. s, 0.045, 0.031) }, 0.03))
			local h = j["hand" .. s]
			local palm = sdf.box(0.03, 0.09, 0.075, { round = 0.014 }):move(h + vec3(0.004 * x, -0.055, -0.005))
			local fingers = {}
			for i = 0, 3 do table.insert(fingers, sdf.capsule(h + vec3(0.004 * x, -0.09, 0.024 - i * 0.02), h + vec3(-0.004 * x, -0.165 + math.abs(i - 1.5) * 0.008, 0.022 - i * 0.02), 0.0095, 0.008)) end
			table.insert(fingers, sdf.capsule(h + vec3(0, -0.03, -0.035), h + vec3(-0.012 * x, -0.095, -0.062), 0.012, 0.0095))
			table.insert(hands, sdf.union({ palm, sdf.union(fingers) }, 0.012))
			table.insert(legs, sdf.union({ limb("thigh" .. s, "shin" .. s, 0.094, 0.06), sdf.capsule(j["shin" .. s], j["foot" .. s] + vec3(0, 0.05, 0), 0.058 * b, 0.042 * b), sdf.ellipsoid(vec3(0.055, 0.12, 0.06) * b):move(j["shin" .. s] + vec3(0, -0.12, 0.022)) }, 0.04))
			local f = j["foot" .. s]
			table.insert(boots, sdf.union({ sdf.capsule(f + vec3(0, 0.13, 0), f, 0.056 * b, 0.054), sdf.box(0.095, 0.075, 0.27, { round = 0.034 }):move(f + vec3(0, -0.05, -0.065)) }, 0.03):subtract(sdf.plane(vec3(0, 1, 0), 0.0), 0))
		end
		local head = sdf.union({
			sdf.ellipsoid(vec3(0.078, 0.105, 0.098)):move(vec3(0, 1.69, 0.0)),
			sdf.ellipsoid(vec3(0.058, 0.07, 0.07)):move(vec3(0, 1.625, -0.028)),
			sdf.capsule(vec3(0, 1.665, -0.092), vec3(0, 1.638, -0.112), 0.009, 0.014),
			sdf.capsule(j.neck, vec3(0, 1.62, 0.01), 0.056 * b, 0.05 * b),
			sdf.ellipsoid(vec3(0.012, 0.03, 0.02)):move(vec3(0.079, 1.665, 0.005)):mirror("x"),
		}, 0.03):subtract(sdf.ellipsoid(vec3(0.02, 0.012, 0.02)):move(vec3(0.031, 1.682, -0.098)):mirror("x"), 0.02)
		local eyes = sdf.sphere(0.0125):move(vec3(0.031, 1.68, -0.082)):mirror("x"):color("#e9e6e0"):union(sdf.sphere(0.0065):move(vec3(0.031, 1.68, -0.0905)):mirror("x"):color("#1b1410"))
		local hair = sdf.ellipsoid(vec3(0.086, 0.1, 0.106)):move(vec3(0, 1.712, 0.01)):subtract(sdf.ellipsoid(vec3(0.07, 0.11, 0.09)):move(vec3(0, 1.65, -0.055)), 0.02):roughen({ amp = 0.006, scale = 0.025, seed = 3 })
		local shirt = sdf.union({ torso, arms[1], arms[2] }, 0.035)
		local v = p.detail
		local function skin(s, res) return s:geo({ voxel = res or v, smooth = 80 }) end
		local cloth = function(g) return g:roughen({ amp = 0.0035, scale = 0.05, octaves = 3, smooth = 80 }) end
		local parts = {
			cloth(skin(shirt)):mat("fabric"):color(p.shirt),
			skin(sdf.union({ hands[1], hands[2] }), v * 0.6):mat("skin"):color(p.skin),
			cloth(skin(sdf.union({ legs[1], legs[2], sdf.ellipsoid(vec3(0.158 * b, 0.1, 0.112 * b)):move(vec3(0, 0.965, 0.008)) }, 0.04))):mat("fabric"):color(p.pants),
			skin(sdf.union({ boots[1], boots[2] }), v * 0.8):mat("leather"):color(p.boots),
			geo.torus(0.142 * b, 0.018, { segs = 40, sides = 8 }):scale(vec3(1, 1.1, 0.78)):move(vec3(0, 1.0, 0.008)):mat("leather"):color("#2b221b"),
			skin(head, v * 0.5):mat("skin"):color(p.skin):bone("head"),
			skin(eyes, 0.003):mat("eye"):bone("head"),
			skin(hair, v * 0.6):mat("fabric"):color(p.hair):bone("head"),
		}
		if p.vest ~= "" then
			local plate = torso:round(0.022):intersect(sdf.box(0.5, 0.4, 0.5, { round = 0.03 }):move(vec3(0, 1.24, 0)), 0.02):subtract(sdf.capsule(vec3(-0.4, 1.42, 0), vec3(0.4, 1.42, 0), 0.075), 0.02)
			table.insert(parts, skin(plate):mat("fabric"):color(p.vest))
			for i = -1, 1 do table.insert(parts, geo.box(0.075, 0.11, 0.04, { bevel = 0.01 }):move(vec3(i * 0.085, 1.12, -0.128 * b)):mat("fabric"):color(p.vest):bone("spine")) end
		end
		-- Weight everything that is not already pinned to a bone, then size it.
		local all = {}
		for _, g in parts do table.insert(all, g) end
		local bones = {}
		for _, r in rigs.humanoid({ bulk = b }) do
			local tip = r.tip
			if not tip then local n, c = 0, vec3(0, 0, 0) for _, q in rigs.humanoid({}) do if q.parent == r.name then n += 1 c += q.pos end end tip = if n > 0 then c / n else r.pos end
			table.insert(bones, { name = r.name, from = r.pos, to = tip, radius = r.radius })
		end
		for i, g in all do if i ~= 6 and i ~= 7 and i ~= 8 and not (p.vest ~= "" and i > 9) then g:skin(bones, { sharpness = 5, smoothing = 4 }) end end
		return geo.merge(all):scale(k)
	end,
}

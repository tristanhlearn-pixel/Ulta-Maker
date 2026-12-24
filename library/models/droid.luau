-- A robot on the humanoid skeleton, so every clip fits. Change paint, accent, glow, height, bulk, or `heavy = 1` for an armoured one.
local rigs = require("rigs")
return {
	skeleton = "humanoid", shape = "capsule", masks = true,
	params = { height = 1.8, bulk = 1, paint = "#d9dbd6", accent = "#e0662a", glow = "#58dcff", heavy = 0, detail = 0.011 },
	build = function(p)
		local j = rigs.joints(rigs.humanoid({}))
		local V, b, v = vec3, p.bulk, p.detail
		local out = {}
		local function add(g, mat, bone, color) g = g:mat(mat):bone(bone) if color then g:color(color) end table.insert(out, g) end
		local function shell(s, bone, color, res) add(s:geo({ voxel = res or v, sharp = 0.6, smooth = 42 }), "droid_shell", bone, color or p.paint) end
		local function frame(g, bone) add(g, "droid_frame", bone) end
		local function light(g, bone) add(g, p.glow .. " glow=4", bone) end
		local function rod(a, c, r) return geo.tube({ a, c }, r, { sides = 14 }) end
		local function groove(s, y, h) return s:subtract(sdf.box(1, h or 0.006, 1):move(V(0, y, 0))) end

		-- Trunk: a chest shell over ribbed discs, so the waist can bend.
		local chest = sdf.box(0.35 * b, 0.27, 0.215 * b, { round = 0.05 }):intersect(sdf.ellipsoid(V(0.225 * b, 0.21, 0.15 * b)), 0.02):move(V(0, 1.335, 0.008))
		chest = chest:subtract(sdf.cylinder(0.062, 0.2, 0.01):move(V(0, 1.5, 0.012)), 0.012)
		chest = chest:subtract(sdf.box(0.008, 0.3, 0.05):move(V(0.062 * b, 1.33, -0.11 * b)):mirror("x")):subtract(sdf.box(0.12 * b, 0.007, 0.06):move(V(0, 1.27, -0.105 * b)))
		shell(chest, "chest")
		shell(sdf.box(0.10 * b, 0.05, 0.02, { round = 0.008 }):move(V(0, 1.395, -0.098 * b)), "chest", p.accent, v * 0.7)
		light(geo.box(0.05 * b, 0.009, 0.006, { bevel = 0.002 }):move(V(0, 1.355, -0.0995 * b)), "chest")
		shell(sdf.box(0.2 * b, 0.2, 0.07, { round = 0.025 }):move(V(0, 1.35, 0.125 * b)), "chest", p.accent)
		for i = -1, 1, 2 do light(geo.cylinder(0.011, 0.012, { segs = 16 }):rotate(V(90, 0, 0)):move(V(0.055 * b * i, 1.40, 0.16 * b + 0.003)), "chest") end
		for i = 0, 4 do frame(geo.cylinder((0.105 - math.abs(i - 1.6) * 0.007) * b, 0.026, { segs = 36, bevel = 0.007 }):scale(V(1, 1, 0.76)):move(V(0, 1.075 + i * 0.032, 0.008)), if i < 3 then "spine" else "chest") end
		shell(groove(sdf.box(0.25 * b, 0.135, 0.18 * b, { round = 0.045 }):subtract(sdf.sphere(0.092 * b):move(V(0.115 * b, -0.075, 0)):mirror("x"), 0.012):move(V(0, 0.985, 0.006)), 1.0), "hips")
		light(geo.box(0.03, 0.02, 0.006, { bevel = 0.002 }):move(V(0, 0.975, -0.086 * b)), "hips")

		-- Head: a smooth helmet with a dark face and two lit eyes.
		frame(geo.cylinder(0.036, 0.13, { segs = 24 }):move(V(0, 1.55, 0.012)), "neck")
		for i = 0, 2 do frame(geo.torus(0.039, 0.007, { segs = 28, sides = 8 }):move(V(0, 1.515 + i * 0.024, 0.012)), "neck") end
		local skull = sdf.ellipsoid(V(0.086, 0.115, 0.104)):move(V(0, 1.695, 0.002)):intersect(sdf.box(0.3, 0.235, 0.3, { round = 0.05 }):move(V(0, 1.70, 0)), 0.02)
		local face = sdf.box(0.132, 0.092, 0.12, { round = 0.03 }):move(V(0, 1.692, -0.085))
		shell(skull:subtract(face, 0.006), "head", nil, v * 0.6)
		add(skull:round(-0.007):intersect(face:round(0.004)):geo({ voxel = v * 0.6, smooth = 60 }), "#07090c rough=0.08 clearcoat=1", "head")
		light(sdf.capsule(V(0.017, 1.700, -0.0935), V(0.043, 1.704, -0.083), 0.0062):mirror("x"):geo({ voxel = 0.0026 }), "head")
		shell(sdf.cylinder(0.031, 0.022, 0.006):rotate(V(0, 0, 90)):move(V(0.086, 1.69, 0.008)):mirror("x"), "head", p.accent, v * 0.6)

		for _, s in { "L", "R" } do
			local x = if s == "L" then -1 else 1
			local sh, el, hd = j["arm" .. s], j["forearm" .. s], j["hand" .. s]
			local hip, kn, ft = j["thigh" .. s], j["shin" .. s], j["foot" .. s]
			local function at(a, c, t) return a + (c - a) * t end
			-- Arm
			frame(rod(V(0.1 * x, 1.43, 0.01), sh, 0.034), "chest")
			frame(geo.sphere(0.052 * b, { segs = 24 }):move(sh), "arm" .. s)
			shell(sdf.ellipsoid(V(0.078, 0.082, 0.082) * b):subtract(sdf.box(0.3, 0.12, 0.3):move(V(0, -0.095, 0)), 0.01):subtract(sdf.box(0.12, 0.3, 0.3):move(V(-0.115 * x, 0, 0)), 0.01):move(sh + V(0.014 * x, 0.012, 0)), "arm" .. s, p.accent)
			frame(rod(sh, el, 0.025), "arm" .. s)
			shell(groove(sdf.capsule(at(sh, el, 0.34), at(sh, el, 0.72), 0.047 * b, 0.041 * b), at(sh, el, 0.62).y), "arm" .. s)
			frame(geo.cylinder(0.036 * b, 0.078 * b, { segs = 28, bevel = 0.006 }):rotate(V(0, 0, 90)):move(el), "forearm" .. s)
			frame(rod(el, hd, 0.021), "forearm" .. s)
			shell(sdf.capsule(at(el, hd, 0.24), at(el, hd, 0.8), 0.049 * b, 0.034 * b):elongate(V(0, 0, 0.008)):subtract(sdf.box(0.02, 0.12, 0.012):move(at(el, hd, 0.5) + V(0.046 * x, 0, 0))), "forearm" .. s)
			light(geo.box(0.006, 0.10, 0.006, { bevel = 0.002 }):move(at(el, hd, 0.5) + V(0.0365 * x * b, 0, 0)), "forearm" .. s)
			-- Hand
			frame(geo.box(0.03, 0.082, 0.07, { bevel = 0.009, bevelSegs = 2 }):move(hd + V(0.004 * x, -0.05, -0.004)), "hand" .. s)
			for i = 0, 2 do
				local z = 0.024 - i * 0.026
				frame(rod(hd + V(0.004 * x, -0.085, z), hd + V(-0.002 * x, -0.128, z - 0.004), 0.0095), "hand" .. s)
				frame(rod(hd + V(-0.002 * x, -0.126, z - 0.004), hd + V(-0.016 * x, -0.166, z - 0.004), 0.008), "hand" .. s)
			end
			frame(rod(hd + V(0, -0.03, -0.034), hd + V(-0.016 * x, -0.092, -0.064), 0.0105), "hand" .. s)
			-- Leg
			frame(geo.sphere(0.062 * b, { segs = 24 }):move(hip), "thigh" .. s)
			frame(rod(hip, kn, 0.033), "thigh" .. s)
			shell(sdf.capsule(at(hip, kn, 0.22), at(hip, kn, 0.74), 0.081 * b, 0.058 * b):elongate(V(0, 0, 0.006)):subtract(sdf.box(0.03, 0.2, 0.014):move(at(hip, kn, 0.45) + V(0.08 * x, 0, 0))), "thigh" .. s)
			frame(geo.cylinder(0.047 * b, 0.092 * b, { segs = 30, bevel = 0.007 }):rotate(V(0, 0, 90)):move(kn), "shin" .. s)
			shell(sdf.ellipsoid(V(0.044, 0.062, 0.03) * b):move(kn + V(0, 0.004, -0.048 * b)), "shin" .. s, p.accent, v * 0.8)
			frame(rod(kn, ft, 0.027), "shin" .. s)
			shell(groove(sdf.union({ sdf.capsule(at(kn, ft, 0.24), at(kn, ft, 0.8), 0.058 * b, 0.042 * b), sdf.ellipsoid(V(0.05, 0.11, 0.05) * b):move(at(kn, ft, 0.35) + V(0, 0, 0.024)) }, 0.03), at(kn, ft, 0.68).y), "shin" .. s)
			frame(geo.sphere(0.041 * b, { segs = 20 }):move(ft), "foot" .. s)
			shell(sdf.box(0.092, 0.07, 0.25, { round = 0.028 }):subtract(sdf.box(0.3, 0.1, 0.2):rotate(V(-20, 0, 0)):move(V(0, 0.072, -0.11)), 0.015):move(ft + V(0.002 * x, -0.047, -0.055)):subtract(sdf.plane(V(0, 1, 0), 0.008)), "foot" .. s)
			frame(geo.box(0.096, 0.018, 0.255, { bevel = 0.006 }):move(V(ft.x + 0.002 * x, 0.010, ft.z - 0.055)), "foot" .. s)
			if p.heavy > 0 then
				shell(sdf.box(0.15, 0.13, 0.19, { round = 0.03 }):subtract(sdf.box(0.12, 0.2, 0.14):move(V(-0.03 * x, -0.05, 0))):move(sh + V(0.05 * x, 0.03, 0)), "arm" .. s)
				shell(sdf.box(0.11, 0.24, 0.05, { round = 0.02 }):move(at(kn, ft, 0.45) + V(0, 0, -0.065 * b)), "shin" .. s, p.accent)
			end
		end
		return geo.merge(out):scale(p.height / 1.8)
	end,
}

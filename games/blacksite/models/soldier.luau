-- Infantry in full kit: high-cut helmet with headset, face cover, plate carrier, pouches and assault pack.
local rigs = require("rigs")
local function bx(w, h, d, p, b, r) local g = geo.box(w, h, d, { bevel = b or 0.006, bevelSegs = 2 }) if r then g:rotate(r) end return g:move(p) end
-- A stuffed fabric pouch: slightly inflated box with a lid, piping and a pull tab. Front faces -Z.
local function pouch(w, h, d, seed)
	local s = sdf.box(w, h, d, { round = math.min(w, h, d) * 0.22 }):union(sdf.ellipsoid(vec3(w * 0.46, h * 0.44, d * 0.62)), 0.010):union(sdf.box(w * 1.04, h * 0.34, d * 1.10, { round = 0.006 }):move(vec3(0, h * 0.36, -d * 0.03)), 0.0025):roughen({ amp = 0.0026, scale = 0.030, octaves = 3, seed = seed })
	local g = s:geo({ voxel = 0.0048, smooth = 70 }):simplify(0.35):uv("box")
	return geo.merge({ g, geo.box(w * 0.22, h * 0.24, 0.003, { bevel = 0.001 }):move(vec3(0, h * 0.16, -d * 0.62)), geo.box(w * 0.34, 0.012, 0.004, { bevel = 0.001 }):move(vec3(0, h * 0.02, -d * 0.60)) })
end
-- Rows of stitched webbing with the raised loops between bar tacks. Lies in XY, faces -Z.
local function molle(w, rows, gap)
	local l, n = {}, math.max(2, math.floor(w / 0.038))
	for i = 0, rows - 1 do
		local y = -(i - (rows - 1) / 2) * gap
		for k = 0, n - 1 do local cw = w / n table.insert(l, geo.box(cw * 0.90, 0.024, 0.0040, { bevel = 0.0016, segs = vec3(3, 1, 1) }):warp(function(v) return v - vec3(0, 0, 0.0035 * math.max(0, 1 - (v.x / (cw * 0.45)) ^ 2)) end):move(vec3((k - (n - 1) / 2) * cw, y, 0))) table.insert(l, geo.box(0.0040, 0.026, 0.0046, { bevel = 0.001 }):move(vec3((k - n / 2) * cw, y, 0.0004))) end
		table.insert(l, geo.box(0.0040, 0.026, 0.0046, { bevel = 0.001 }):move(vec3(w / 2, y, 0.0004)))
	end
	return geo.merge(l)
end
-- Flat webbing strap following a path; `out` points away from the body.
local function strap(pts, w, t, n) return geo.sweep({ vec3(-w / 2, -t / 2, 0), vec3(w / 2, -t / 2, 0), vec3(w / 2, t / 2, 0), vec3(-w / 2, t / 2, 0) }, geo.spline(pts, n or 24)) end
return {
	skeleton = "humanoid", shape = "capsule", masks = true, lods = { { 0.45, 14 }, { 0.16, 34 }, { 0.06, 75 } },
	params = { seed = 1, pack = true, cloth = "#50504b", gear = "#8a7a5c", helmet = "#7d7053", mask = "#2b2c2d", detail = 0.013, enemy = false },
	build = function(p)
		local r = rng(p.seed) local b = 1.06
		local j = rigs.joints(rigs.humanoid({}))
		local function limb(a, c, ra, rc) return sdf.capsule(j[a], j[c], ra * b, rc * b) end
		-- Loose combat clothing with folds gathered at joints and boot tops.
		local function folds(s, a, c, n, rad, amp) for i = 1, n do local t = (i - 0.5) / n + r:range(-0.04, 0.04) local q = a:lerp(c, t) s = s:union(sdf.torus(rad * lerp(1.02, 0.94, t), amp * r:range(0.6, 1.3)):rotate(vec3(r:range(-24, 24), r:range(0, 90), r:range(-24, 24))):move(q), 0.018) end return s end
		local torso = sdf.union({ sdf.ellipsoid(vec3(0.165, 0.14, 0.118)):move(vec3(0, 0.99, 0.01)), sdf.ellipsoid(vec3(0.160, 0.16, 0.112)):move(vec3(0, 1.15, 0.005)), sdf.ellipsoid(vec3(0.196, 0.18, 0.130)):move(vec3(0, 1.33, 0.01)), sdf.capsule(vec3(-0.170, 1.432, 0.012), vec3(0.170, 1.432, 0.012), 0.074), sdf.capsule(vec3(0, 1.45, 0.02), vec3(0, 1.54, 0.012), 0.092, 0.070) }, 0.09)
		local up, low, boots, hands = { torso }, { sdf.ellipsoid(vec3(0.172, 0.11, 0.125)):move(vec3(0, 0.955, 0.008)) }, {}, {}
		for _, s in { "L", "R" } do
			local x = if s == "L" then -1 else 1
			local arm = sdf.union({ sdf.ellipsoid(vec3(0.084, 0.098, 0.088)):move(j["arm" .. s] + vec3(0.010 * x, -0.012, 0)), limb("arm" .. s, "forearm" .. s, 0.074, 0.060), limb("forearm" .. s, "hand" .. s, 0.060, 0.044) }, 0.03)
			arm = folds(arm, j["arm" .. s], j["forearm" .. s], 5, 0.060, 0.0075) arm = folds(arm, j["forearm" .. s], j["hand" .. s], 6, 0.050, 0.0065) table.insert(up, arm)
			local leg = sdf.union({ limb("thigh" .. s, "shin" .. s, 0.104, 0.076), sdf.capsule(j["shin" .. s], j["foot" .. s] + vec3(0, 0.12, 0), 0.074, 0.066) }, 0.04)
			leg = folds(leg, j["thigh" .. s] - vec3(0, 0.05, 0), j["shin" .. s], 5, 0.088, 0.0090) leg = folds(leg, j["shin" .. s] + vec3(0, 0.05, 0), j["foot" .. s] + vec3(0, 0.13, 0), 7, 0.070, 0.0090) table.insert(low, leg)
			local f = j["foot" .. s]
			table.insert(boots, sdf.union({ sdf.capsule(f + vec3(0, 0.15, 0.004), f, 0.056, 0.052), sdf.capsule(f + vec3(0, -0.035, 0.020), f + vec3(0.004 * x, -0.045, -0.130), 0.049, 0.045), sdf.ellipsoid(vec3(0.049, 0.045, 0.060)):move(f + vec3(0.004 * x, -0.040, -0.115)), sdf.box(0.090, 0.030, 0.255, { round = 0.014 }):move(f + vec3(0.002 * x, -0.072, -0.052)) }, 0.022):roughen({ amp = 0.002, scale = 0.03, seed = 4 }))
			local h = j["hand" .. s] local fl = {}
			for i = 0, 3 do table.insert(fl, sdf.capsule(h + vec3(0.004 * x, -0.085, 0.026 - i * 0.021), h + vec3(-0.012 * x, -0.125, 0.024 - i * 0.021), 0.0118, 0.0110)) table.insert(fl, sdf.capsule(h + vec3(-0.012 * x, -0.125, 0.024 - i * 0.021), h + vec3(-0.040 * x, -0.132, 0.022 - i * 0.021), 0.0108, 0.0095)) end
			table.insert(fl, sdf.capsule(h + vec3(0, -0.03, -0.038), h + vec3(-0.022 * x, -0.092, -0.058), 0.0140, 0.0110))
			table.insert(hands, sdf.union({ sdf.box(0.036, 0.095, 0.084, { round = 0.015 }):move(h + vec3(0.004 * x, -0.052, -0.004)), sdf.union(fl), sdf.capsule(h + vec3(0, 0.02, 0), h, 0.036, 0.034) }, 0.010))
		end
		local v = p.detail
		local function mesh(s, res) return s:geo({ voxel = res or v, smooth = 80 }):simplify(0.42):uv("box") end
		local soft = {
			mesh(sdf.union(up, 0.03):roughen({ amp = 0.004, scale = 0.05, octaves = 4, seed = 2 })):mat("cloth"):color(p.cloth),
			mesh(sdf.union(low, 0.035):roughen({ amp = 0.0045, scale = 0.055, octaves = 4, seed = 6 })):mat("cloth"):color(p.cloth),
			mesh(sdf.union(hands), v * 0.55):mat("glove"),
			mesh(sdf.union(boots), v * 0.7):mat("leather"):color("#3a3128"),
		}
		local bones = {}
		for _, q in rigs.humanoid({ bulk = b }) do local tip = q.tip if not tip then local n, c = 0, vec3(0, 0, 0) for _, k in rigs.humanoid({}) do if k.parent == q.name then n += 1 c += k.pos end end tip = if n > 0 then c / n else q.pos end table.insert(bones, { name = q.name, from = q.pos, to = tip, radius = q.radius }) end
		for _, g in soft do g:skin(bones, { sharpness = 5, smoothing = 5 }) end
		local hard = {}
		local function add(g, bone, mat, col) g:mat(mat) if col then g:color(col) end g:bone(bone) table.insert(hard, g) end
		-- Head: covered face, eyes, neck gaiter.
		local head = sdf.union({ sdf.ellipsoid(vec3(0.079, 0.106, 0.099)):move(vec3(0, 1.69, 0)), sdf.ellipsoid(vec3(0.060, 0.070, 0.074)):move(vec3(0, 1.625, -0.028)), sdf.capsule(vec3(0, 1.665, -0.094), vec3(0, 1.640, -0.112), 0.010, 0.015) }, 0.03)
		local brow = head:intersect(sdf.box(0.3, 0.040, 0.3):move(vec3(0, 1.690, -0.1))):subtract(sdf.ellipsoid(vec3(0.021, 0.013, 0.02)):move(vec3(0.031, 1.684, -0.099)):mirror("x"), 0.016)
		add(mesh(brow, 0.0042), "head", "skin", "#b07f62")
		add(mesh(sdf.sphere(0.0122):move(vec3(0.031, 1.682, -0.0835)):mirror("x"):color("#d8d5ce"):union(sdf.sphere(0.0062):move(vec3(0.031, 1.682, -0.0915)):mirror("x"):color("#1a1310")), 0.0026), "head", "eye")
		local cover = head:round(0.004):subtract(sdf.box(0.128, 0.036, 0.14, { round = 0.014 }):move(vec3(0, 1.688, -0.10)), 0.006):union(sdf.capsule(vec3(0, 1.50, 0.015), vec3(0, 1.62, 0.008), 0.072, 0.062), 0.03)
		for i = 1, 5 do cover = cover:union(sdf.torus(0.066 + i * 0.0012, 0.0062):rotate(vec3(r:range(-16, 16), 0, r:range(-16, 16))):move(vec3(0, 1.595 - i * 0.020, 0.010)), 0.010) end
		add(mesh(cover:roughen({ amp = 0.002, scale = 0.02, seed = 3 }), 0.0060), "head", "cloth", p.mask)
		-- Helmet shell, rim, rails, shroud, counterweight pouch, strap and goggles pushed up.
		local dome = sdf.ellipsoid(vec3(0.119, 0.114, 0.139)):move(vec3(0, 1.708, 0.012))
		local shell = dome:subtract(sdf.ellipsoid(vec3(0.107, 0.104, 0.127)):move(vec3(0, 1.706, 0.012))):subtract(sdf.box(0.4, 0.2, 0.5):rotate(vec3(-15, 0, 0)):move(vec3(0, 1.590, 0.010)), 0.005):subtract(sdf.box(0.4, 0.11, 0.105, { round = 0.035 }):move(vec3(0, 1.672, 0.012)), 0.012):union(sdf.torus(0.108, 0.0045):scale(vec3(1, 1, 1.18)):rotate(vec3(-15, 0, 0)):move(vec3(0, 1.692, 0.012)):intersect(sdf.box(0.4, 0.4, 0.4):subtract(sdf.box(0.5, 0.2, 0.115):move(vec3(0, 1.67, 0.012)))), 0.003)
		add(mesh(shell, 0.0045), "head", "helmet", p.helmet)
		for _, x in { -1, 1 } do
			add(bx(0.012, 0.020, 0.130, vec3(0.1130 * x, 1.7280, 0.012), 0.004, vec3(0, 0, -8 * x)), "head", "polymer", "#26251f")
			-- Headset: cup, foam ring, arm and mic boom.
			add(geo.cylinder(0.034, 0.030, { segs = 28, bevel = 0.009 }):scale(vec3(1, 1, 1.25)):rotate(vec3(0, 0, 90)):move(vec3(0.1000 * x, 1.668, 0.010)), "head", "polymer", "#3b3a30")
			add(geo.torus(0.031, 0.009, { segs = 28, sides = 10 }):scale(vec3(1, 1, 1.25)):rotate(vec3(0, 0, 90)):move(vec3(0.0835 * x, 1.668, 0.010)), "head", "polymer", "#121212")
			add(geo.tube(geo.spline({ vec3(0.108 * x, 1.700, 0.012), vec3(0.120 * x, 1.708, 0.014), vec3(0.117 * x, 1.728, 0.014) }, 10), 0.0045, { sides = 8 }), "head", "polymer", "#1c1c1a")
			add(geo.tube(geo.spline({ vec3(0.092 * x, 1.690, 0.050), vec3(0.074 * x, 1.625, 0.020), vec3(0.030 * x, 1.572, -0.060), vec3(0, 1.566, -0.074) }, 20), 0.0035, { sides = 6 }):scale(vec3(1, 1, 1)), "head", "webbing", "#3a372c")
		end
		add(geo.tube(geo.spline({ vec3(-0.100, 1.650, -0.020), vec3(-0.088, 1.622, -0.090), vec3(-0.040, 1.618, -0.126) }, 14), 0.0032, { sides = 6 }), "head", "polymer", "#111111") add(geo.capsule(0.007, 0.022):rotate(vec3(0, 0, 80)):move(vec3(-0.036, 1.618, -0.128)), "head", "polymer", "#111111")
		add(bx(0.040, 0.046, 0.018, vec3(0, 1.752, -0.120), 0.004, vec3(-18, 0, 0)), "head", "gunmetal") add(bx(0.022, 0.030, 0.026, vec3(0, 1.766, -0.134), 0.004, vec3(-18, 0, 0)), "head", "gunmetal")
		add(pouch(0.078, 0.050, 0.030, 3):rotate(vec3(14, 180, 0)):move(vec3(0, 1.722, 0.150)), "head", "nylon", p.gear)
		for i = 0, 3 do add(bx(0.052, 0.016, 0.004, vec3(-0.050 + i * 0.034, 1.806 - math.abs(i - 1.5) * 0.010, 0.030 - (i % 2) * 0.05), 0.0015, vec3(-6, 0, 24 - i * 16)), "head", "webbing", "#5a513d") end
		do
			local frame = sdf.box(0.168, 0.074, 0.070, { round = 0.026 }):move(vec3(0, 1.686, -0.092)):subtract(sdf.ellipsoid(vec3(0.079, 0.106, 0.099)):move(vec3(0, 1.69, 0)))
			add(mesh(frame:subtract(sdf.box(0.142, 0.050, 0.05, { round = 0.020 }):move(vec3(0, 1.686, -0.134)), 0.003), 0.0042), "head", "polymer", "#1b1a18") add(mesh(sdf.box(0.144, 0.052, 0.030, { round = 0.014 }):move(vec3(0, 1.686, -0.1065)), 0.0042), "head", "visor") add(geo.torus(0.112, 0.0085, { segs = 40, sides = 8 }):scale(vec3(0.98, 1.6, 1.12)):rotate(vec3(5, 0, 0)):move(vec3(0, 1.690, 0.010)), "head", "webbing", "#2b2922")
		end
		-- Plate carrier: front and back plates, shoulder straps, cummerbund, webbing, magazines, radio.
		local vest = torso:round(0.030):intersect(sdf.box(0.300, 0.330, 0.6, { round = 0.03 }):move(vec3(0, 1.255, 0)), 0.02):subtract(sdf.capsule(vec3(0, 1.47, -0.3), vec3(0, 1.47, 0.3), 0.075), 0.02):union(torso:round(0.024):intersect(sdf.box(0.7, 0.150, 0.5, { round = 0.02 }):move(vec3(0, 1.155, 0)), 0.01), 0.008)
		for _, x in { -1, 1 } do add(strap({ vec3(0.085 * x, 1.330, -0.150), vec3(0.098 * x, 1.440, -0.136), vec3(0.106 * x, 1.522, -0.050), vec3(0.108 * x, 1.532, 0.030), vec3(0.100 * x, 1.440, 0.140), vec3(0.090 * x, 1.33, 0.160) }, 0.062, 0.020, 36):subdivide(1):relax(1), "chest", "nylon", p.gear) add(strap({ vec3(0.085 * x, 1.340, -0.163), vec3(0.098 * x, 1.448, -0.150), vec3(0.106 * x, 1.538, -0.052), vec3(0.108 * x, 1.547, 0.030) }, 0.026, 0.005, 24), "chest", "webbing", "#6d6147") end
		add(mesh(vest:roughen({ amp = 0.002, scale = 0.05, seed = 9 }), 0.0085), "chest", "nylon", p.gear)
		add(molle(0.250, 3, 0.038):move(vec3(0, 1.322, -0.166)), "chest", "webbing", p.gear)
		for i = -1, 1 do
			add(pouch(0.076, 0.125, 0.036, 10 + i):move(vec3(i * 0.084, 1.185, -0.182)), "chest", "nylon", p.gear)
			add(bx(0.060, 0.040, 0.022, vec3(i * 0.084, 1.262, -0.180), 0.004), "chest", "polymer", "#23221d")
		end
		for _, x in { -1, 1 } do add(pouch(0.066, 0.120, 0.052, 20 + x):rotate(vec3(0, 58 * -x, 0)):move(vec3(0.186 * x, 1.165, -0.128)), "spine", "nylon", p.gear) end
		add(bx(0.052, 0.110, 0.034, vec3(-0.150, 1.330, -0.158), 0.006, vec3(0, 24, 0)), "chest", "polymer", "#1d1e1b") add(geo.tube(geo.spline({ vec3(-0.160, 1.385, -0.150), vec3(-0.176, 1.500, -0.110), vec3(-0.182, 1.620, -0.090) }, 14), 0.0036, { sides = 6 }), "chest", "polymer", "#0f0f0f")
		-- Belt, holster and leg pouch.
		add(geo.torus(0.176, 0.009, { segs = 44, sides = 8 }):scale(vec3(1.02, 2.8, 0.78)):move(vec3(0, 0.995, 0.008)), "hips", "webbing", p.gear) add(pouch(0.12, 0.13, 0.05, 31):rotate(vec3(0, 200, 0)):move(vec3(-0.120, 0.955, 0.128)), "hips", "nylon", p.gear) add(bx(0.040, 0.150, 0.075, vec3(0.200, 0.880, 0.010), 0.012, vec3(6, 0, 3)), "thighR", "polymer", "#1f1f1c") add(bx(0.030, 0.075, 0.040, vec3(0.204, 0.985, 0.022), 0.008, vec3(-12, 0, 3)), "thighR", "polymer", "#151515")
		for _, s in { "L", "R" } do local k = j["shin" .. s] add(mesh(sdf.ellipsoid(vec3(0.062, 0.080, 0.030)):move(k + vec3(0, 0.005, -0.075)):union(sdf.box(0.09, 0.03, 0.02, { round = 0.008 }):move(k + vec3(0, 0.005, -0.094)), 0.012), 0.006), "shin" .. s, "polymer", "#5d543f") for _, y in { 0.05, -0.05 } do add(geo.torus(0.078, 0.007, { segs = 24, sides = 6 }):scale(vec3(1, 1.6, 1)):move(k + vec3(0, y, 0.002)), "shin" .. s, "webbing", "#4e4634") end end
		if p.pack then
			-- Three-day pack: main bag, lid, front pocket, side bottle pouches, compression straps, grab handle.
			local z = 0.242
			local bag = sdf.box(0.325, 0.490, 0.185, { round = 0.070 }):move(vec3(0, 1.262, z)):union(sdf.ellipsoid(vec3(0.150, 0.215, 0.110)):move(vec3(0, 1.235, z + 0.012)), 0.03):union(sdf.box(0.312, 0.110, 0.196, { round = 0.050 }):move(vec3(0, 1.478, z - 0.004)), 0.016)
			bag = bag:subtract(sdf.torus(0.150, 0.004):rotate(vec3(90, 0, 0)):scale(vec3(1, 1.36, 1)):move(vec3(0, 1.250, z + 0.066)), 0.004):subtract(sdf.box(0.32, 0.006, 0.2, { round = 0.002 }):move(vec3(0, 1.420, z)), 0.006):roughen({ amp = 0.0055, scale = 0.075, octaves = 4, seed = 14 })
			add(mesh(bag, 0.0085), "chest", "nylon", p.gear)
			add(pouch(0.225, 0.200, 0.066, 41):rotate(vec3(0, 180, 0)):move(vec3(0, 1.155, z + 0.112)), "chest", "nylon", p.gear)
			add(molle(0.216, 4, 0.036):rotate(vec3(0, 180, 0)):move(vec3(0, 1.140, z + 0.160)), "chest", "webbing", p.gear) add(molle(0.216, 2, 0.036):rotate(vec3(-10, 180, 0)):move(vec3(0, 1.345, z + 0.126)), "chest", "webbing", p.gear)
			add(bx(0.120, 0.060, 0.006, vec3(0, 1.474, z + 0.098), 0.002, vec3(-14, 0, 0)), "chest", "webbing", "#94855f")
			for _, x in { -1, 1 } do
				add(pouch(0.105, 0.190, 0.080, 50 + x):rotate(vec3(0, 90 * -x, 0)):move(vec3(0.200 * x, 1.140, z + 0.008)), "chest", "nylon", p.gear) add(molle(0.090, 3, 0.036):rotate(vec3(0, 90 * -x, 0)):move(vec3(0.253 * x, 1.130, z + 0.008)), "chest", "webbing", p.gear)
				for _, y in { 1.300, 1.375 } do add(geo.tube(geo.spline({ vec3(0.120 * x, y, z - 0.090), vec3(0.168 * x, y - 0.004, z - 0.010), vec3(0.140 * x, y - 0.010, z + 0.088), vec3(0.080 * x, y - 0.012, z + 0.112) }, 16), 0.0052, { sides = 6 }):scale(vec3(1, 1, 1)), "chest", "webbing", "#6d6147") add(bx(0.028, 0.024, 0.010, vec3(0.158 * x, y - 0.008, z + 0.052), 0.003, vec3(0, 56 * x, 0)), "chest", "polymer", "#2a271e") end
				add(geo.tube(geo.spline({ vec3(0.070 * x, 1.050, z + 0.150), vec3(0.074 * x, 0.990, z + 0.140), vec3(0.082 * x, 0.930, z + 0.120) }, 8), 0.0042, { sides = 5 }), "chest", "webbing", "#6d6147")
			end
			add(geo.tube(geo.spline({ vec3(-0.045, 1.520, z - 0.070), vec3(-0.030, 1.562, z - 0.072), vec3(0.030, 1.562, z - 0.072), vec3(0.045, 1.520, z - 0.070) }, 16), 0.0090, { sides = 8 }), "chest", "webbing", "#6d6147")
			add(geo.capsule(0.052, 0.300, { rings = 6 }):rotate(vec3(0, 0, 90)):move(vec3(0, 0.985, z + 0.030)):roughen({ amp = 0.006, scale = 0.05, seed = 4 }), "chest", "cloth", "#5b5846")
		end
		local all = {} for _, g in soft do table.insert(all, g) end for _, g in hard do table.insert(all, g) end
		return geo.merge(all)
	end,
}

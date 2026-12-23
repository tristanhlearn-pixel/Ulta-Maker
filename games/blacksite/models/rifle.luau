-- 5.56 carbine. Bore along -Z at y = 0, origin above the grip. Moving parts: bolt, handle, mag, trigger.
local function bx(w, h, d, x, y, z, b) return geo.box(w, h, d, { bevel = b or 0.0012, bevelSegs = 2 }):move(vec3(x, y, z)) end
local function rod(r, z0, z1, x, y, o) return geo.cylinder(r, math.abs(z1 - z0), o or { segs = 28, bevel = 0.0006 }):rotate(vec3(90, 0, 0)):move(vec3(x or 0, y or 0, (z0 + z1) * 0.5)) end
local function pin(x, y, z, r, len) return geo.cylinder(r, len or 0.040, { segs = 20, bevel = 0.0005 }):rotate(vec3(0, 0, 90)):move(vec3(x, y, z)) end
local function screw(x, y, z, r, side)
	local s = geo.cylinder(r, 0.004, { segs = 24, bevel = 0.0006 }):subtract(geo.cylinder(r * 0.52, 0.004, { segs = 6 }):move(vec3(0, 0.0022, 0)))
	return s:rotate(vec3(0, 0, -90 * side)):move(vec3(x, y, z))
end
-- Picatinny: 10 mm pitch, dovetail section.
local function rail(z0, z1, y, x)
	local sec = { vec3(-0.0078, 0, 0), vec3(0.0078, 0, 0), vec3(0.0078, 0.0022, 0), vec3(0.0106, 0.0050, 0), vec3(0.0106, 0.0064, 0), vec3(0.0084, 0.0088, 0), vec3(-0.0084, 0.0088, 0), vec3(-0.0106, 0.0064, 0), vec3(-0.0106, 0.0050, 0), vec3(-0.0078, 0.0022, 0) }
	local base = geo.box(0.0156, 0.0050, z1 - z0, { bevel = 0.0004 }):move(vec3(x or 0, y + 0.0024, (z0 + z1) / 2))
	local list, n = { base }, math.floor((z1 - z0) / 0.010)
	for i = 0, n - 1 do table.insert(list, geo.extrude(sec, 0.0052, { bevel = 0.0004 }):move(vec3(x or 0, y, z0 + 0.0048 + i * 0.010))) end
	return geo.merge(list)
end
return {
	masks = true, lods = false, shadows = false,
	build = function(p)
		local metal, poly_ = {}, {}
		local function m(g) table.insert(metal, g) return g end
		local function pl(g) table.insert(poly_, g) return g end
		-- Upper receiver: a forged tube with flats, port and forward assist.
		local upper = sdf.box(0.0350, 0.0340, 0.2000, { round = 0.0060 }):move(vec3(0, 0.0040, 0.0000)):union(sdf.cylinder(0.0185, 0.2000, 0.002):rotate(vec3(90, 0, 0)), 0.004):union(sdf.box(0.020, 0.012, 0.200, { round = 0.002 }):move(vec3(0, 0.0215, 0)), 0.004)
		upper = upper:union(sdf.cylinder(0.0088, 0.030, 0.0015):rotate(vec3(90, 0, 0)):rotate(vec3(0, 24, 0)):move(vec3(0.0205, 0.0045, 0.064)), 0.004):union(sdf.box(0.010, 0.022, 0.018, { round = 0.004 }):move(vec3(0.0180, 0.0040, 0.0400)), 0.005)
		upper = upper:subtract(sdf.box(0.020, 0.0175, 0.0640, { round = 0.0022 }):move(vec3(0.0215, 0.0025, -0.0200)), 0.0008):subtract(sdf.box(0.05, 0.0016, 0.21):move(vec3(0, -0.0135, 0)), 0.0004)
		m(upper:geo({ voxel = 0.00125, sharp = 1, smooth = 35 }))
		m(rail(-0.0990, 0.0990, 0.0268))
		-- Port cover hanging open on its hinge.
		m(bx(0.0018, 0.0170, 0.0620, 0.0218, -0.0145, -0.0200, 0.0007):rotate(vec3(0, 0, 0))) m(rod(0.0016, -0.054, 0.014, 0.0198, -0.0072))
		-- Lower receiver with flared magwell.
		local lower = sdf.box(0.0300, 0.0280, 0.1500, { round = 0.004 }):move(vec3(0, -0.0270, 0.0150)):union(sdf.box(0.0320, 0.0640, 0.0680, { round = 0.0035 }):move(vec3(0, -0.0440, -0.0600)), 0.004)
		lower = lower:union(sdf.box(0.0360, 0.0060, 0.0720, { round = 0.0026 }):move(vec3(0, -0.0735, -0.0600)), 0.003):union(sdf.cylinder(0.0175, 0.028, 0.002):rotate(vec3(90, 0, 0)):move(vec3(0, -0.0010, 0.1000)), 0.005)
		lower = lower:subtract(sdf.box(0.0240, 0.0900, 0.0580, { round = 0.002 }):move(vec3(0, -0.0560, -0.0600)), 0.001):subtract(sdf.box(0.05, 0.0150, 0.0340, { round = 0.004 }):move(vec3(0.0393, -0.0460, -0.0600)), 0.002):subtract(sdf.box(0.05, 0.0150, 0.0340, { round = 0.004 }):move(vec3(-0.0393, -0.0460, -0.0600)), 0.002)
		m(lower:geo({ voxel = 0.00125, sharp = 1, smooth = 35 }))
		-- Trigger guard, controls and pins, on both sides.
		m(geo.tube(geo.spline({ vec3(0, -0.040, -0.0260), vec3(0, -0.0590, -0.0220), vec3(0, -0.0680, -0.0040), vec3(0, -0.0670, 0.0200), vec3(0, -0.0560, 0.0350) }, 24), 0.0030, { sides = 10 }):scale(vec3(1.9, 1, 1)))
		for _, q in { { 0.0060, -0.0270, 0.0035 }, { 0.0330, -0.0250, 0.0030 }, { -0.0890, -0.0210, 0.0042 }, { 0.0790, -0.0205, 0.0042 } } do m(pin(0, q[2], q[1], q[3], 0.0335)) end
		m(bx(0.0050, 0.0120, 0.0120, 0.0185, -0.0420, -0.0215, 0.0016)) m(bx(0.0040, 0.0260, 0.0100, -0.0178, -0.0270, -0.0180, 0.0014)) m(bx(0.0052, 0.0100, 0.0170, -0.0182, -0.0165, -0.0180, 0.002))
		m(pin(-0.0165, -0.0240, 0.0480, 0.0062, 0.0050)) m(bx(0.0040, 0.0056, 0.0230, -0.0195, -0.0240, 0.0390, 0.0014):rotate(vec3(0, 0, 0)))
		m(pin(0.0165, -0.0240, 0.0480, 0.0062, 0.0050)) m(bx(0.0040, 0.0050, 0.0150, 0.0195, -0.0240, 0.0430, 0.0014))
		-- Quad-rail handguard: a vented tube with a toothed rail on each face, delta ring behind.
		local hg = geo.cylinder(0.0236, 0.2300, { segs = 40, bevel = 0.0008 }):rotate(vec3(90, 0, 0)):subtract(geo.cylinder(0.0205, 0.25, { segs = 32 }):rotate(vec3(90, 0, 0)))
		local holes = {}
		for i = 0, 6 do for _, a in { 45, 135, 225, 315 } do table.insert(holes, geo.cylinder(0.0052, 0.02, { segs = 14 }):rotate(vec3(0, 0, 90)):move(vec3(0.0220, 0, -0.0900 + i * 0.0300)):rotate(vec3(0, 0, a))) end end
		m(hg:subtract(holes):move(vec3(0, 0, -0.2160)):smooth(30))
		for i = 0, 3 do m(rail(-0.3300, -0.1030, 0.0218):rotate(vec3(0, 0, i * 90))) end
		m(rod(0.0262, -0.1000, -0.1060, 0, 0, { segs = 44, bevel = 0.0012 })) m(geo.lathe({ { 0.0190, 0 }, { 0.0268, 0.0010 }, { 0.0262, 0.0070 }, { 0.0215, 0.0125 }, { 0.0190, 0.0130 }, { 0.0190, 0 } }, { segs = 44, smooth = 35 }):rotate(vec3(-90, 0, 0)):move(vec3(0, 0, -0.0990)))
		-- Ribbed ladder covers on the sides, and a stubby vertical grip.
		for _, sd in { -1, 1 } do for i = 0, 10 do pl(bx(0.0040, 0.0230, 0.0078, sd * 0.0322, 0, -0.1190 - i * 0.0100, 0.0012)) end pl(bx(0.0026, 0.0205, 0.1080, sd * 0.0312, 0, -0.1690, 0.0008)) end
		local vg = sdf.capsule(vec3(0, -0.0480, -0.2900), vec3(0, -0.1180, -0.2860), 0.0158, 0.0172):union(sdf.box(0.0300, 0.0140, 0.0500, { round = 0.004 }):move(vec3(0, -0.0360, -0.2900)), 0.010):union(sdf.cylinder(0.0186, 0.0080, 0.003):move(vec3(0, -0.1290, -0.2856)), 0.004)
		for i = 0, 6 do vg = vg:subtract(sdf.torus(0.0182, 0.0016):move(vec3(0, -0.0590 - i * 0.0086, -0.2893)), 0.001) end
		pl(vg:geo({ voxel = 0.0015, smooth = 50 }))
		-- Front sight on the gas block, folded up.
		m(bx(0.0180, 0.0300, 0.0240, 0, 0.0080, -0.3520, 0.003)) m(bx(0.0150, 0.0130, 0.0300, 0, 0.0265, -0.3500, 0.002))
		for _, sd in { -1, 1 } do m(geo.tube(geo.spline({ vec3(sd * 0.0062, 0.0300, -0.3500), vec3(sd * 0.0078, 0.0500, -0.3500), vec3(sd * 0.0100, 0.0700, -0.3500) }, 10), 0.0026, { sides = 8 }):scale(vec3(1, 1, 1))) end m(rod(0.0010, 0, 0.022, 0, 0, { segs = 10 }):rotate(vec3(90, 0, 0)):move(vec3(0, 0.0660, -0.3500))) m(bx(0.0170, 0.0050, 0.0130, 0, 0.0480, -0.3500, 0.001))
		-- Barrel, gas block and flash hider.
		m(rod(0.0088, -0.1000, -0.4900)) m(rod(0.0125, -0.3380, -0.3660))
		local fh = geo.lathe({ { 0.0070, 0 }, { 0.0112, 0.0008 }, { 0.0112, 0.0140 }, { 0.0102, 0.0155 }, { 0.0112, 0.0170 }, { 0.0112, 0.0540 }, { 0.0100, 0.0560 }, { 0.0066, 0.0560 }, { 0.0066, 0.0300 }, { 0.0040, 0.0300 }, { 0.0040, 0 }, { 0.0070, 0 } }, { smooth = 40, segs = 36 })
		for i = 0, 4 do fh = fh:subtract(geo.box(0.0040, 0.0290, 0.0300, { bevel = 0.0016 }):move(vec3(0, 0.0370, 0.0130)):rotate(vec3(0, i * 60 - 30, 0))) end
		m(fh:rotate(vec3(-90, 0, 0)):move(vec3(0, 0, -0.4880)))
		-- Buffer tube and collapsible stock.
		m(rod(0.0146, 0.1000, 0.2750)) m(rod(0.0186, 0.1080, 0.1150, 0, 0, { segs = 12, bevel = 0.001 }))
		local stock = sdf.box(0.0380, 0.0420, 0.1500, { round = 0.012 }):move(vec3(0, 0.0000, 0.2350)):union(sdf.box(0.0300, 0.1180, 0.0360, { round = 0.009 }):move(vec3(0, -0.0320, 0.3000)), 0.016):union(sdf.capsule(vec3(0, -0.0240, 0.1900), vec3(0, -0.0720, 0.2900), 0.0105, 0.0120), 0.014):union(sdf.box(0.044, 0.026, 0.115, { round = 0.010 }):move(vec3(0, 0.0100, 0.2280)), 0.008)
		stock = stock:subtract(sdf.box(0.06, 0.020, 0.040, { round = 0.007 }):rotate(vec3(26, 0, 0)):move(vec3(0, -0.0330, 0.2520)), 0.003)
		pl(stock:geo({ voxel = 0.0022, smooth = 45 }))
		local pad = {} for i = 0, 8 do table.insert(pad, bx(0.0330, 0.0095, 0.0130, 0, 0.0220 - i * 0.0132, 0.3230, 0.0026)) end pl(geo.merge(pad)) pl(bx(0.0310, 0.1200, 0.0080, 0, -0.0310, 0.3180, 0.002))
		-- Pistol grip with finger swell and stippled panels.
		local grip = sdf.capsule(vec3(0, -0.0480, 0.0480), vec3(0, -0.1240, 0.0760), 0.0170, 0.0180):scale(vec3(0.92, 1, 1)):union(sdf.box(0.0270, 0.0920, 0.0420, { round = 0.012 }):rotate(vec3(-20, 0, 0)):move(vec3(0, -0.0880, 0.0600)), 0.008):union(sdf.ellipsoid(vec3(0.0125, 0.0100, 0.0110)):move(vec3(0, -0.0790, 0.0350)), 0.008):union(sdf.ellipsoid(vec3(0.011, 0.012, 0.016)):move(vec3(0, -0.0400, 0.0720)), 0.012)
		pl(grip:geo({ voxel = 0.0016, smooth = 60 }))
		-- Holographic sight: armoured hood around a tilted window, battery box in front, buttons behind.
		local base = sdf.box(0.0400, 0.0240, 0.0940, { round = 0.004 }):move(vec3(0, 0.0490, -0.0220)):union(sdf.box(0.0300, 0.0180, 0.0320, { round = 0.004 }):move(vec3(0, 0.0560, -0.0560)), 0.006):union(sdf.cylinder(0.0105, 0.0480, 0.002):rotate(vec3(0, 0, 90)):move(vec3(0, 0.0520, -0.0600)), 0.003)
		m(base:geo({ voxel = 0.0012, sharp = 1, smooth = 35 }))
		local hood = sdf.box(0.0500, 0.0480, 0.0400, { round = 0.0075 }):move(vec3(0, 0.0790, 0.0020)):subtract(sdf.box(0.0388, 0.0345, 0.0800, { round = 0.0050 }):move(vec3(0, 0.0790, 0.0020)), 0.0012):subtract(sdf.box(0.0900, 0.0400, 0.0400):rotate(vec3(38, 0, 0)):move(vec3(0, 0.1140, -0.0290)), 0.0015)
		hood = hood:subtract(sdf.box(0.0600, 0.0200, 0.0180, { round = 0.004 }):move(vec3(0, 0.0790, 0.0010)):intersect(sdf.box(0.0486, 0.2, 0.2):shell(0.0010)), 0.0006)
		m(hood:geo({ voxel = 0.0011, sharp = 1, smooth = 35 }))
		for _, sd in { -1, 1 } do m(screw(sd * 0.0246, 0.0930, 0.0120, 0.0028, sd)) m(screw(sd * 0.0246, 0.0650, 0.0120, 0.0028, sd)) end
		m(bx(0.0300, 0.0100, 0.0800, 0, 0.0360, -0.0220, 0.002)) m(geo.cylinder(0.0070, 0.0120, { segs = 6, bevel = 0.001 }):rotate(vec3(0, 0, 90)):move(vec3(0.0220, 0.0380, -0.0040))) m(bx(0.0090, 0.0060, 0.0300, -0.0215, 0.0370, -0.0080, 0.002))
		m(geo.cylinder(0.0128, 0.0070, { segs = 30, bevel = 0.001 }):rotate(vec3(0, 0, 90)):move(vec3(0.0270, 0.0520, -0.0600))) for i = 0, 1 do pl(bx(0.0120, 0.0070, 0.0040, -0.0085 + i * 0.0170, 0.0490, 0.0260, 0.0016)) end
		local glass = geo.box(0.0392, 0.0350, 0.0008):move(vec3(0, 0.0790, 0.0000)):mat("holo_glass")
		-- Markings.
		local function tag(name, w, h, x, y, z, yaw) return geo.plane(w, h):rotate(vec3(90, 0, 0)):uv("fit"):rotate(vec3(0, yaw, 0)):move(vec3(x, y, z)):mat(name) end
		local marks = geo.merge({ tag("mark_sight", 0.0300, 0.0075, -0.02015, 0.0510, -0.0300, -90), tag("mark_lower", 0.0400, 0.0160, -0.01625, -0.0600, -0.0600, -90), tag("mark_fire", 0.0240, 0.0110, -0.01515, -0.0150, 0.0480, -90) })
		-- Weapon light on the right rail and a laser box up top, with tape-switch cable.
		m(rod(0.0112, -0.2700, -0.3420, 0.0420, 0.0060)) m(rod(0.0142, -0.3380, -0.3660, 0.0420, 0.0060, { segs = 32, bevel = 0.0012 })) m(bx(0.0140, 0.0140, 0.0260, 0.0330, 0.0040, -0.3050, 0.002)) m(rod(0.0118, -0.2600, -0.2720, 0.0420, 0.0060, { segs = 14, bevel = 0.001 }))
		local bulb = rod(0.0118, -0.3655, -0.3665, 0.0420, 0.0060):mat("bulb")
		m(bx(0.0220, 0.0080, 0.0340, 0, 0.0370, 0.0720, 0.0015)) m(bx(0.0150, 0.0070, 0.0300, 0, 0.0430, 0.0740, 0.0015)) m(pin(0, 0.0390, 0.0860, 0.0036, 0.0280))
		-- Magazine with ribbed walls and a visible top round.
		local mag, path = {}, {}
		local function curve(a) return vec3(0, -0.0420 - a * 0.1700, -0.0600 - a * a * 0.0400) end
		for i = 0, 16 do table.insert(path, curve(i / 16)) end
		local sec = {}
		for i = 0, 27 do local t = i / 28 * math.pi * 2 local c, q = math.cos(t), math.sin(t) table.insert(sec, vec3(math.sign(c) * math.abs(c) ^ 0.35 * 0.0112, math.sign(q) * math.abs(q) ^ 0.35 * 0.0285, 0)) end
		table.insert(mag, geo.sweep(sec, path))
		for i = 0, 8 do local a = 0.36 + i * 0.066 table.insert(mag, geo.box(0.0240, 0.0050, 0.0440, { bevel = 0.0012 }):rotate(vec3(math.deg(math.atan(a * 0.08 / 0.17)), 0, 0)):move(curve(a) + vec3(0, 0, 0.003))) end
		table.insert(mag, geo.box(0.0238, 0.1100, 0.0060, { bevel = 0.0012 }):rotate(vec3(16, 0, 0)):move(curve(0.62) + vec3(0, 0, -0.0275)))
		table.insert(mag, geo.box(0.0270, 0.0130, 0.0640, { bevel = 0.0035, bevelSegs = 3 }):rotate(vec3(25, 0, 0)):move(curve(1.0) + vec3(0, -0.0020, 0.0005)))
		local bolt = geo.merge({ bx(0.0070, 0.0150, 0.0700, 0.0125, 0.0025, -0.0200, 0.001), rod(0.0090, -0.0550, 0.0150, 0.0040, 0.0020) }):mat("steel_bare")
		local handle = geo.merge({ bx(0.0120, 0.0056, 0.1000, 0, 0.0225, 0.0600, 0.001), bx(0.0460, 0.0080, 0.0130, 0, 0.0225, 0.1090, 0.002), bx(0.0120, 0.0090, 0.0200, -0.0230, 0.0225, 0.1040, 0.002) }):mat("gunmetal")
		local trig = geo.tube(geo.spline({ vec3(0, -0.0390, 0.0060), vec3(0, -0.0480, 0.0010), vec3(0, -0.0570, -0.0030) }, 10), 0.0026, { sides = 10 }):scale(vec3(1.5, 1, 1)):mat("gunmetal")
		return {
			body = geo.merge({ geo.merge(metal):mat("gunmetal"), geo.merge(poly_):mat("polymer"):color("#1d1d1c"), marks, glass, bulb }),
			bolt = bolt, handle = handle, trigger = trig, mag = geo.merge(mag):mat("polymer"):color("#2a2823"),
		}
	end,
}

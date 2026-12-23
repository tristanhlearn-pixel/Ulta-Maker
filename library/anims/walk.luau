-- One full stride (two steps). Contact is at phase 0 (right foot) and 0.5 (left foot).
return { length = 1.04, events = { { 0, "step" }, { 0.52, "step" } }, pose = function(t, ph)
	local a = ph * math.pi * 2
	local function leg(o)
		local s, c = math.cos(a + o), math.sin(a + o)
		-- Forward swing lifts the knee; the planted leg stays nearly straight.
		local swing = math.max(0, -c)
		local thigh = s * 24 + swing * 14
		local knee = -5 - swing * 38.599999999999994 - math.max(0, c) * 3.0
		local ankle = -thigh - knee - 4 * 0.2 + math.max(0, -s) * 22 * math.max(0, c + 0.3) * -1 + math.max(0, s) * 7.699999999999999
		return thigh, knee, clamp(ankle, -45, 32)
	end
	local tr, kr, fr = leg(0)
	local tl, kl, fl = leg(math.pi)
	local s = math.cos(a)
	return {
		["hips.pos"] = vec3(math.sin(a) * 0.018, -0.0224 - math.cos(a * 2) * 0.014, 0), hips = vec3(-1.40, s * 3.60, math.sin(a) * 1.50),
		spine = vec3(-1.40, -s * 3.60, 0), chest = vec3(-1.20, -s * 6, 0), neck = vec3(1.60, s * 3.00, 0), head = vec3(1.60, s * 2.70, 0),
		thighR = vec3(tr, 0, 1), shinR = vec3(kr, 0, 0), footR = vec3(fr, 0, 0), thighL = vec3(tl, 0, -1), shinL = vec3(kl, 0, 0), footL = vec3(fl, 0, 0),
		armR = vec3(-s * 22, 0, 7), armL = vec3(s * 22, 0, -7), forearmR = vec3(18 - s * 7.70, 0, -4), forearmL = vec3(18 + s * 7.70, 0, 4),
	}
end }

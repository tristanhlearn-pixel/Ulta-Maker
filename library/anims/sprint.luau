-- One full stride (two steps). Contact is at phase 0 (right foot) and 0.5 (left foot).
return { length = 0.56, events = { { 0, "step" }, { 0.28, "step" } }, pose = function(t, ph)
	local a = ph * math.pi * 2
	local function leg(o)
		local s, c = math.cos(a + o), math.sin(a + o)
		-- Forward swing lifts the knee; the planted leg stays nearly straight.
		local swing = math.max(0, -c)
		local thigh = s * 50 + swing * 44
		local knee = -18 - swing * 108.6 - math.max(0, c) * 10.799999999999999
		local ankle = -thigh - knee - 22 * 0.2 + math.max(0, -s) * 38 * math.max(0, c + 0.3) * -1 + math.max(0, s) * 13.299999999999999
		return thigh, knee, clamp(ankle, -45, 32)
	end
	local tr, kr, fr = leg(0)
	local tl, kl, fl = leg(math.pi)
	local s = math.cos(a)
	return {
		["hips.pos"] = vec3(math.sin(a) * 0.01, -0.0640 - math.cos(a * 2) * 0.04, 0), hips = vec3(-7.70, s * 7.80, math.sin(a) * 3.25),
		spine = vec3(-7.70, -s * 7.80, 0), chest = vec3(-6.60, -s * 13, 0), neck = vec3(8.80, s * 6.50, 0), head = vec3(8.80, s * 5.85, 0),
		thighR = vec3(tr, 0, 1), shinR = vec3(kr, 0, 0), footR = vec3(fr, 0, 0), thighL = vec3(tl, 0, -1), shinL = vec3(kl, 0, 0), footL = vec3(fl, 0, 0),
		armR = vec3(-s * 56, 0, 7), armL = vec3(s * 56, 0, -7), forearmR = vec3(92 - s * 19.60, 0, -4), forearmL = vec3(92 + s * 19.60, 0, 4),
	}
end }

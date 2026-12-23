-- One full stride (two steps). Contact is at phase 0 (right foot) and 0.5 (left foot).
return { length = 0.66, events = { { 0, "step" }, { 0.33, "step" } }, pose = function(t, ph)
	local a = ph * math.pi * 2
	local function leg(o)
		local s, c = math.cos(a + o), math.sin(a + o)
		-- Forward swing lifts the knee; the planted leg stays nearly straight.
		local swing = math.max(0, -c)
		local thigh = s * 40 + swing * 34
		local knee = -16 - swing * 84.6 - math.max(0, c) * 9.6
		local ankle = -thigh - knee - 15 * 0.2 + math.max(0, -s) * 34 * math.max(0, c + 0.3) * -1 + math.max(0, s) * 11.899999999999999
		return thigh, knee, clamp(ankle, -45, 32)
	end
	local tr, kr, fr = leg(0)
	local tl, kl, fl = leg(math.pi)
	local s = math.cos(a)
	return {
		["hips.pos"] = vec3(math.sin(a) * 0.012, -0.0544 - math.cos(a * 2) * 0.034, 0), hips = vec3(-5.25, s * 6.00, math.sin(a) * 2.50),
		spine = vec3(-5.25, -s * 6.00, 0), chest = vec3(-4.50, -s * 10, 0), neck = vec3(6.00, s * 5.00, 0), head = vec3(6.00, s * 4.50, 0),
		thighR = vec3(tr, 0, 1), shinR = vec3(kr, 0, 0), footR = vec3(fr, 0, 0), thighL = vec3(tl, 0, -1), shinL = vec3(kl, 0, 0), footL = vec3(fl, 0, 0),
		armR = vec3(-s * 42, 0, 7), armL = vec3(s * 42, 0, -7), forearmR = vec3(82 - s * 14.70, 0, -4), forearmL = vec3(82 + s * 14.70, 0, 4),
	}
end }

-- Loose ground cover: broken twigs, bark plates and charcoal lumps in one small patch.
return {
	params = { seed = 1, kind = "twigs" }, shadows = true, cull = 26, masks = true,
	build = function(p)
		local r = rng(p.seed * 91 + 7) local list = {}
		if p.kind == "twigs" then
			for i = 1, 9 do
				local a, len = r:range(0, 6.28), r:range(0.12, 0.62) local d = vec3(math.cos(a), r:range(-0.03, 0.16), math.sin(a)) local c = r:inCircle(0.34) + vec3(0, r:range(0.004, 0.030), 0) local side = vec3(-d.z, 0.2, d.x) * r:range(-0.07, 0.07)
				table.insert(list, geo.tube({ c - d * len * 0.5, c + side * len, c + d * len * 0.5 }, function(t) return r:range(0.0045, 0.0060) * (1.25 - t * 0.8) * (0.7 + len) end, { sides = 5 }))
				if r:chance(0.5) then table.insert(list, geo.tube({ c, c + (d + side * 9 + vec3(0, 0.25, 0)) * len * 0.35 }, function(t) return 0.0040 * (1.1 - t * 0.8) end, { sides = 4 })) end
			end
		else
			for i = 1, 8 do local s = r:range(0.018, 0.060) table.insert(list, geo.ico(s, 1):scale(vec3(r:range(0.7, 1.5), r:range(0.45, 0.9), r:range(0.7, 1.4))):roughen({ amp = s * 0.5, scale = s * 0.9, octaves = 2, seed = p.seed * 20 + i }):rotate(vec3(r:range(0, 90), r:range(0, 360), 0)):move(r:inCircle(0.30) + vec3(0, s * 0.22, 0))) end
			return geo.merge(list):flat():mat("ash")
		end
		return geo.merge(list):mat("charred")
	end,
}

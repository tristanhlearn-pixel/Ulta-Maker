-- Swaying pine needles.
return { texture = "pine_branch", side = "double", blend = "clip", wind = 0.012, subsurface = 0.35, reflectance = 0.25, surface = [[
	let tint = hash21(floor(c.wpos.xz * 0.06)); s.albedo *= mix(vec3<f32>(0.85, 0.95, 0.9), vec3<f32>(1.15, 1.1, 0.9), tint) * c.ao;
	s.normal = normalize(vec3<f32>(s.normal.x, abs(s.normal.y) * 0.6 + 0.45, s.normal.z));
]] }

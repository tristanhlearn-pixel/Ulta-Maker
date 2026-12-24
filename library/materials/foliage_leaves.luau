-- Swaying broad leaves.
return { texture = "leaves", side = "double", blend = "clip", wind = 0.018, subsurface = 0.45, reflectance = 0.3, uniforms = { season = vec3(1, 1, 1) }, surface = [[
	let tint = hash21(floor(c.wpos.xz * 0.05)); s.albedo *= season * mix(vec3<f32>(0.9, 0.95, 0.85), vec3<f32>(1.2, 1.08, 0.85), tint);
	s.normal = normalize(vec3<f32>(s.normal.x, abs(s.normal.y) * 0.6 + 0.45, s.normal.z));
]] }

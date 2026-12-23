-- Opaque needle mass for the inside of conifers and for trees too far away to show sprays.
return { side = "double", rough = 0.9, reflectance = 0.2, subsurface = 0.2, wind = 0.01, surface = [[
	let tint = hash21(floor(c.wpos.xz * 0.06)); let n = noise3(c.wpos * vec3<f32>(3.1, 2.2, 3.1)) + noise3(c.wpos * 9.0) * 0.6; s.albedo *= mix(srgb(0.13, 0.17, 0.10), srgb(0.31, 0.37, 0.22), sat(0.5 + n * 0.75)) * mix(vec3<f32>(0.85, 0.95, 0.9), vec3<f32>(1.15, 1.1, 0.9), tint);
	s.normal = normalize(vec3<f32>(s.normal.x + n * 0.35, abs(s.normal.y) * 0.6 + 0.40, s.normal.z - n * 0.35));
]] }

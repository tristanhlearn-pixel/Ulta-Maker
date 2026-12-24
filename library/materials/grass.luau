-- Swaying grass cards.
return { texture = "grass_blades", side = "double", blend = "clip", wind = 0.22, subsurface = 0.5, reflectance = 0.2, surface = [[
	let v = noise2(c.wpos.xz * 0.05) * 0.5 + 0.5; s.albedo *= mix(vec3<f32>(0.8, 0.92, 0.7), vec3<f32>(1.25, 1.12, 0.85), v); s.normal = normalize(mix(s.normal, vec3<f32>(0.0, 1.0, 0.0), 0.75)); s.ao = mix(0.5, 1.0, sat((1.0 - c.uv.y) * 1.6));
]] }

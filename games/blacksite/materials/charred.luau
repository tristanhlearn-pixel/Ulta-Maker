-- Black at the base where fire burned hottest, fading to scorched grey-brown timber high up.
return { texture = "char_bark", size = 0.9, rough = 1, wind = 0, uniforms = { burn = 1.0 }, surface = [[
	let up = smoothstep(2.0, 15.0, c.wpos.y - 0.0 + noise3(c.wpos * vec3<f32>(1.2, 0.35, 1.2)) * 5.0) * (1.0 - burn * 0.35); let l = luma(s.albedo);
	s.albedo = mix(s.albedo, vec3<f32>(0.115, 0.098, 0.082) * (0.45 + l * 9.0), up * 0.75); s.albedo *= mix(0.5, 1.0, smoothstep(0.1, 0.8, c.ao)); let ash = smoothstep(0.35, 0.9, s.normal.y) * smoothstep(-0.1, 0.35, noise3(c.wpos * 7.0)); s.albedo = mix(s.albedo, vec3<f32>(0.17, 0.168, 0.162), ash * 0.55);
]] }

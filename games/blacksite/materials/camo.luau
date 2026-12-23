-- Faded ripstop combat cloth; `a`, `b`, `d` are the pattern colours.
return { color = "#ffffff", rough = 0.93, reflectance = 0.25, uniforms = { a = "#5b5a48", b = "#3c3d30", d = "#77705a", scale = 1.0 }, surface = [[
	let q = c.uv * scale; let f = smoothstep(0.9, 0.2, c.dist); let w = vec2<f32>(fbm2(q * 9.0, 4), fbm2(q * 9.0 + 5.0, 4)) * 0.09; let p = (q + w);
	let k1 = smoothstep(0.02, 0.05, fbm2(p * vec2<f32>(9.0, 14.0), 4)); let k2 = smoothstep(0.10, 0.13, fbm2(p * vec2<f32>(13.0, 20.0) + 7.0, 4)); let k3 = smoothstep(0.24, 0.27, fbm2(p * vec2<f32>(18.0, 30.0) + 13.0, 3));
	var k = mix(a, b, k1); k = mix(k, d, k2); k = mix(k, vec3<f32>(0.028, 0.027, 0.022), k3);
	let th = noise2(q * 1500.0) * f; let rip = (smoothstep(0.93, 1.0, abs(cos(q.x * 390.0))) + smoothstep(0.93, 1.0, abs(cos(q.y * 390.0)))) * f; let sm = fbm2(q * 5.0, 4);
	k *= 0.92 + th * 0.10 + rip * 0.05 + sm * 0.25; k = mix(k, k * 1.5 + 0.015, smoothstep(0.58, 0.8, c.edge) * 0.5); k *= mix(0.4, 1.0, smoothstep(0.2, 0.85, c.ao)); k = mix(k, vec3<f32>(0.21, 0.185, 0.145), smoothstep(0.05, 0.45, fbm2(q * 3.0 + 2.0, 5)) * 0.35);
	s.albedo *= k; s.rough = 0.92 + th * 0.05; s.normal = normalize(s.normal + vec3<f32>(th, -th, rip) * 0.10);
]] }

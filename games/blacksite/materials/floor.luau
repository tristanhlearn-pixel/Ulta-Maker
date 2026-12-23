-- Water stands in the low spots of the slab, so puddles have believable shores.
return { texture = "concrete_floor", size = 5, rough = 1, metal = 0, uniforms = { water = 0.5 }, surface = [[
	let p = c.wpos.xz; let far = smoothstep(4.0, 26.0, c.dist);
	let g = fbm2(p * 0.16 + 3.7, 5) * 0.5 + 0.5 + fbm2(p * 0.9, 3) * 0.10; let lvl = g + (0.6 - s.height) * 0.35;
	let damp = smoothstep(1.02 - water * 0.62, 1.12 - water * 0.62, lvl + 0.10) * step(0.5, c.wnormal.y); let pool = smoothstep(1.06 - water * 0.62, 1.09 - water * 0.62, lvl) * step(0.5, c.wnormal.y);
	s.albedo *= 1.0 - damp * 0.5; s.rough = mix(s.rough, 0.42, damp * 0.8);
	let ripple = vec3<f32>(noise2(p * 7.0 + time * 0.25), 0.0, noise2(p * 7.0 - time * 0.2 + 9.0)) * 0.006;
	s.normal = normalize(mix(s.normal, c.wnormal + ripple, pool)); s.rough = mix(s.rough, 0.035, pool); s.albedo = mix(s.albedo, s.albedo * vec3<f32>(0.62, 0.60, 0.54), pool); s.ao = mix(s.ao, 1.0, pool); s.reflectance = mix(0.4, 0.55, pool);
	// Footpaths through settled dust.
	let dust = smoothstep(0.05, 0.4, fbm2(p * 0.35 + 11.0, 5) + 0.12) * (1.0 - damp); s.albedo = mix(s.albedo, vec3<f32>(0.33, 0.30, 0.25), dust * 0.35); s.rough = mix(s.rough, 1.0, dust * 0.6);
]] }

-- Thick ice: blue depth, white cracks, frost on top.
return { space = "object", rough = 0.08, reflectance = 0.45, uniforms = { deep = "#1f6f9c", pale = "#cfeaf5", cracks = 1 }, subsurface = 0.35, surface = [[
	let v = -c.view; var glow = 0.0;
	// Two layers of cracks, the second seen through the surface.
	for (var i = 0; i < 3; i++) { let p = c.pos + refract(v, c.wnormal, 0.76) * g_frame * (0.03 + f32(i) * 0.09); let k = cells2(p.xz * 2.3 + p.y * 1.9 + f32(i) * 7.0); glow += smoothstep(0.045, 0.0, k.y) * (0.75 - f32(i) * 0.22); }
	let cloud = fbm3u(c.pos * 2.2, 4); let frost = smoothstep(0.45, 0.95, c.wnormal.y * 0.7 + cloud * 0.6);
	s.albedo = mix(deep, pale, sat(cloud * 0.45 + glow * cracks * 0.8 + frost * 0.75 + pow(1.0 - abs(dot(c.view, c.wnormal)), 3.0) * 0.5));
	s.rough = mix(0.06, 0.6, frost); s.normal = normalize(s.normal + (vec3<f32>(noise3u(c.pos * 8.0), noise3u(c.pos * 8.0 + 3.0), noise3u(c.pos * 8.0 + 6.0)) - 0.5) * 0.16);
]] }

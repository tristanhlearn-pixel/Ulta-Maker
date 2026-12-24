-- Snow lying on anything: put it on rocks, roofs, crates. `amount` 0 to 1; the rest shows `under`.
return { uniforms = { under = "#5a544d", amount = 0.6 }, surface = [[
	let n = fbm3(c.wpos * 3.0, 4); let up = c.wnormal.y + n * 0.45 - (1.0 - c.ao) * 0.3; let k = smoothstep(1.0 - amount * 1.35, 1.16 - amount * 1.35, up);
	let rock = under * (0.7 + 0.5 * (fbm3u(c.wpos * 9.0, 4))); let glint = step(0.992, hash31(floor(c.wpos * 240.0))) * smoothstep(9.0, 2.0, c.dist);
	s.albedo = mix(rock, vec3<f32>(0.86, 0.90, 0.96), k); s.rough = mix(0.85, 0.62, k) - glint * k * 0.5; s.subsurface = k * 0.3;
	s.normal = normalize(mix(s.normal, normalize(s.normal + vec3<f32>(n, 0.6, -n) * 0.35), k));
]] }

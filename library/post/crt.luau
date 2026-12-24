-- Old television: curved glass, scan lines, colour fringes and a rolling band.
return { uniforms = { curve = 0.12, lines = 0.35, fringe = 1.5 }, code = [[
	let q = uv * 2.0 - 1.0; let v = q * (1.0 + curve * dot(q.yx, q.yx) * 0.5); let u = v * 0.5 + 0.5; let o = vec2<f32>(fringe * texel.x, 0.0);
	color = vec3<f32>(scene(u + o).r, scene(u).g, scene(u - o).b);
	color *= 1.0 - lines * (0.5 + 0.5 * cos(u.y * 300.0 * TAU)); color *= 0.94 + 0.06 * step(0.5, fract(px.x / 3.0)); color *= 1.0 + 0.08 * smoothstep(0.12, 0.0, abs(fract(u.y - time * 0.12) - 0.5)); color *= 1.25;
	let inside = step(abs(v.x), 1.0) * step(abs(v.y), 1.0); color *= inside * (1.0 - 0.45 * pow(max(abs(v.x), abs(v.y)), 6.0));
]] }

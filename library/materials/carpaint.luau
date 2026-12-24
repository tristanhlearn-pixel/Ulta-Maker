-- Car paint: metal flakes under a clear coat, darker toward the edges.
return { space = "object", metal = 0.6, rough = 0.38, clearcoat = 1, clearcoatRough = 0.03, uniforms = { paint = "#a3121c", edge = "#22030a" }, surface = [[
	let f = hash33(floor(c.pos * 900.0)) - 0.5; let near = smoothstep(7.0, 1.0, c.dist); let v = abs(dot(c.view, c.wnormal));
	s.albedo = mix(edge, paint, pow(v, 0.7)) * (1.0 + f.x * 0.25 * near); s.normal = normalize(s.normal + f * 0.18 * near);
]] }

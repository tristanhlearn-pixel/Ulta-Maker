-- Invisible hot air that makes everything behind it shimmer. Put it on a plane or a cylinder; `strength` bends more.
return { fog = false, side = "double", uniforms = { strength = 1, rise = 1.4, size = 0.35 }, surface = [[
	let q = c.wpos / size - vec3<f32>(0.0, time * rise / size, 0.0);
	let n = vec2<f32>(noise3u(q), noise3u(q + 11.0)) - 0.5; let soft = smoothstep(0.0, 0.6, abs(dot(c.view, c.wnormal))) * smoothstep(0.0, 0.5, behind(c));
	s.unlit = true; s.albedo = scene(c, n * 0.022 * strength * soft, 0.0);
]] }

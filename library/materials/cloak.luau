-- Invisibility: a body made of bent light. `amount` 0 is fully hidden, 1 shows a glowing outline.
return { fog = false, uniforms = { amount = 0.35, tint = "#7fd8ff" }, surface = [[
	let rim = pow(1.0 - abs(dot(c.view, c.wnormal)), 2.5); let n = noise3u(c.wpos * 7.0 + vec3<f32>(0.0, time * 1.4, 0.0)) - 0.5;
	let side = (view.view_from_world * vec4<f32>(c.wnormal, 0.0)).xy;
	s.unlit = true; s.albedo = scene(c, side * 0.03 * (0.4 + rim) + n * 0.01, 0.12) * (1.0 - rim * 0.12) + tint * rim * amount * (0.6 + n);
]] }

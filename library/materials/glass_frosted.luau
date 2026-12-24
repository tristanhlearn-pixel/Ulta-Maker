-- Milky glass: shapes behind it blur. `blur` from 0 to 1.
return { space = "object", fog = false, rough = 0.5, uniforms = { tint = "#e4eef2", blur = 0.5 }, surface = [[
	let n = vec2<f32>(noise3u(c.pos * 60.0), noise3u(c.pos * 60.0 + 7.0)) - 0.5;
	let rim = pow(1.0 - abs(dot(c.view, c.wnormal)), 3.0);
	s.unlit = true; s.albedo = scene(c, c.wnormal.xy * 0.012 + n * 0.006, blur) * tint * 0.92 + rim * 0.12;
]] }

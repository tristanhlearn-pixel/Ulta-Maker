-- Burns away: raise `amount` from 0 to 1, e.g. world.tween on a value and e:set("amount", v). The edge glows.
return { space = "object", blend = "clip", side = "double", uniforms = { tint = "#8f9499", amount = 0.45, glow = "#ff7a20", width = 0.06, grain = 5 }, rough = 0.6, surface = [[
	let n = fbm3u(c.pos * grain, 4); let k = n - amount * 1.2 + 0.1;
	let edge = smoothstep(width, 0.0, k);
	s.albedo = mix(tint, vec3<f32>(0.02), smoothstep(width * 3.0, width, k));
	s.emissive = glow * edge * edge * 7.0; s.alpha = select(0.0, 1.0, k > 0.0);
]] }

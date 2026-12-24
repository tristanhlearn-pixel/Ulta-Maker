-- Swirling gateway for a disc or an arch: a tunnel of light that seems to go deep. Uses the UVs, centre at 0.5.
return { unlit = true, side = "double", fog = false, blend = "alpha", uniforms = { inner = "#1a0b3d", outer = "#8a4dff", spin = 1 }, surface = [[
	let q = c.uv * 2.0 - 1.0; let r = length(q); let a = atan2(q.y, q.x);
	var glow = vec3<f32>(0.0);
	for (var i = 0; i < 4; i++) { let f = f32(i); let z = 1.0 / (r + 0.12) * 0.35 + time * (0.35 + f * 0.05) * spin; let w = a / TAU * (3.0 + f) + z * 0.6; glow += pow(noise2u(vec2<f32>(sin(a + z) * 2.0 + f * 5.0, z * 3.0 + cos(a) * 2.0)), 3.0) * mix(outer, vec3<f32>(1.0), 0.25) * smoothstep(0.0, 0.7, r) * (0.8 + 0.4 * sin(w * TAU)); }
	let edge = smoothstep(0.16, 0.0, abs(r - 0.86 - (noise2u(vec2<f32>(a * 3.0, time * 1.5)) - 0.5) * 0.12));
	s.albedo = inner * (1.0 - r * 0.6) + glow * 0.9 + outer * edge * 3.0; s.alpha = smoothstep(1.0, 0.9, r + (noise2u(vec2<f32>(a * 5.0, time * 2.0)) - 0.5) * 0.1);
]] }

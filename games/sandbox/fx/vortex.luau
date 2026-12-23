-- Everything here is custom WGSL: a spiral that tightens as it rises, coloured by speed.
return {
	rate = 1500, life = { 1.6, 2.6 }, shape = { type = "ring", radius = 1.6, thickness = 0.3 }, size = { 0.03, 0.09 }, blend = "add", sprite = "soft", glow = 3,
	uniforms = { twist = 7, hot = "#7fd8ff", cold = "#6a2bff" },
	init = [[ p.custom = vec4<f32>(rand(), length(p.pos.xz - E.world[3].xz), 0.0, 0.0); p.vel = vec3<f32>(0.0); ]],
	update = [[
		let c = E.world[3].xyz;
		let r = p.custom.y * (1.0 - t * 0.85) * (1.0 + 0.15 * sin(time * 3.0 + p.custom.x * 20.0));
		let a = atan2(p.pos.z - c.z, p.pos.x - c.x) + twist * dt / max(r, 0.15);
		let goal = vec3<f32>(c.x + cos(a) * r, c.y + t * t * 3.6, c.z + sin(a) * r);
		p.vel = (goal - p.pos) / dt;
	]],
	look = [[ color = vec4<f32>(mix(hot, cold, smoothstep(0.0, 0.8, t + (seed - 0.5) * 0.4)), color.a * smoothstep(0.0, 0.1, t) * (1.0 - t)); ]],
}

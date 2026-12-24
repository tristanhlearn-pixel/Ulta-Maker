-- Open water with real waves, refraction, depth colour and foam. `world.water{...}` puts it in place and sets its waves.
return { weather = false, rough = 0.05, reflectance = 0.5, fog = true, uniforms = {
	w1 = { -0.5, -0.86, 0.12, 18 }, w2 = { -0.81, -0.59, 0.07, 11 }, w3 = { 0.12, -0.99, 0.045, 7.2 }, w4 = { -0.99, -0.14, 0.027, 4.7 }, w5 = { 0.56, -0.83, 0.018, 3.1 }, w6 = { -0.7, -0.71, 0.012, 1.9 },
	steep = 0.8, shallow = "#2b8f8a", deep = "#04222e", foam = "#dfeaea", clarity = 6, ripples = 1,
}, functions = [[
fn sea_fade(w: vec4<f32>, far: f32) -> f32 { return w.z * (1.0 - smoothstep(w.w * 14.0, w.w * 40.0, far)); }
fn sea_move(q: vec2<f32>, t: f32, w: vec4<f32>, steep: f32, far: f32) -> vec3<f32> {
	let k = TAU / w.w; let f = k * dot(w.xy, q) - sqrt(9.81 * k) * t; let a = sea_fade(w, far);
	return vec3<f32>(w.x * cos(f) * steep * a, sin(f) * a, w.y * cos(f) * steep * a);
}
// Slope along x and z, and how much the surface is pressed together there.
fn sea_tilt(q: vec2<f32>, t: f32, w: vec4<f32>, steep: f32, far: f32) -> vec3<f32> {
	let k = TAU / w.w; let f = k * dot(w.xy, q) - sqrt(9.81 * k) * t; let a = k * sea_fade(w, far);
	return vec3<f32>(w.x * cos(f) * a, w.y * cos(f) * a, sin(f) * a * steep);
}
fn sea_ripple(p: vec2<f32>, t: f32) -> f32 { return noise2(p * 0.7 + vec2<f32>(t * 0.45, t * 0.3)) * 0.5 + noise2(rot2(1.1) * p * 1.9 - vec2<f32>(t * 0.6, -t * 0.4)) * 0.22 + noise2(rot2(2.6) * p * 5.1 + vec2<f32>(t * 1.0, t * 0.8)) * 0.07; }
]], vertex = [[
	let far = distance(p.xz, view.world_position.xz); let q = p.xz;
	p += sea_move(q, time, w1, steep, far) + sea_move(q, time, w2, steep, far) + sea_move(q, time, w3, steep, far) + sea_move(q, time, w4, steep, far) + sea_move(q, time, w5, steep, far) + sea_move(q, time, w6, steep, far);
]], surface = [[
	let far = c.dist; var q = c.wpos.xz;
	q -= (sea_move(q, time, w1, steep, far) + sea_move(q, time, w2, steep, far) + sea_move(q, time, w3, steep, far)).xz;
	let g = sea_tilt(q, time, w1, steep, far) + sea_tilt(q, time, w2, steep, far) + sea_tilt(q, time, w3, steep, far) + sea_tilt(q, time, w4, steep, far) + sea_tilt(q, time, w5, steep, far) + sea_tilt(q, time, w6, steep, far);
	let e = 0.05 + far * 0.004; let h = sea_ripple(q, time);
	let r = vec2<f32>(sea_ripple(q + vec2<f32>(e, 0.0), time) - h, sea_ripple(q + vec2<f32>(0.0, e), time) - h) / e * 0.14 * ripples * (1.0 - smoothstep(15.0, 400.0, far) * 0.85);
	s.normal = normalize(vec3<f32>(-g.x - r.x, 1.0 - g.z, -g.y - r.y));
	if !c.front { s.normal = -s.normal; }
	let d = behind(c); let bend = s.normal.xz * 0.05 * sat(d * 0.6) / (1.0 + far * 0.06);
	let clear = exp(-d / clarity * vec3<f32>(1.9, 0.62, 0.45));
	s.through = scene(c, bend, 0.0) * clear * (1.0 - 0.9 * pow(1.0 - sat(dot(c.view, s.normal)), 5.0));
	// Light caught inside the crests turns them green when the sun is behind them.
	let crest = sat(g.z * 1.4 + 0.25);
	s.albedo = mix(deep, shallow, sat(crest * 0.55 + dot(clear, vec3<f32>(0.3)) * 0.6)) * (1.0 - dot(clear, vec3<f32>(0.33))) * 0.8;
	let lace = noise2u(q * 1.7 + h * 1.5) * 0.6 + noise2u(q * 5.3 - h) * 0.4;
	let white = max(smoothstep(0.42, 0.75, g.z + (lace - 0.5) * 0.45), smoothstep(0.75, 0.05, d + (lace - 0.5) * 0.7 + h * 0.3) * step(0.01, d)) * smoothstep(0.35, 0.6, lace);
	s.albedo = mix(s.albedo, foam * 0.85, white); s.through *= 1.0 - white;
	s.rough = mix(0.045 + smoothstep(40.0, 1200.0, far) * 0.2, 0.75, white);
]] }

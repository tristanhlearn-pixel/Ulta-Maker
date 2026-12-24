-- Clouds with depth: lit by the sun, drifting, casting shadows on the land. Set the painted sky's own `clouds` to 0.
-- cover 0.3 scattered, 0.5 broken, 0.8 overcast; bottom and top in metres; storm darkens their undersides.
return { stage = "light", scale = 0.5, order = -10, textures = { cloud = "cloud_noise" }, uniforms = { cover = 0.5, thick = 1, bottom = 1300, top = 3300, size = 1, wind = vec3(14, 0, 6), storm = 0, shade = 0.55, top_light = "#7f9cc4", low_light = "#9aa3b0", sun_gain = 1, glow = 0 }, functions = [[
fn cloud_at(p: vec3<f32>) -> vec2<f32> {
	let q = fract(p); let z = q.z * 64.0; let a = floor(z); let xy = q.xy * 62.0 + 1.0;
	let ta = vec2<f32>(a % 8.0, floor(a / 8.0)); let b = (a + 1.0) % 64.0; let tb = vec2<f32>(b % 8.0, floor(b / 8.0));
	return mix(cloud((ta * 64.0 + xy) / 512.0).rg, cloud((tb * 64.0 + xy) / 512.0).rg, z - a);
}
// Height within the layer from the curved ground, so clouds sink behind the horizon.
fn cloud_level(p: vec3<f32>, eye: vec3<f32>, bottom: f32, top: f32) -> f32 { let d = p.xz - eye.xz; return (p.y + dot(d, d) / 12742000.0 - bottom) / (top - bottom); }
fn cloud_density(p: vec3<f32>, h: f32, cover: f32, size: f32, drift: vec3<f32>, fine: bool) -> f32 {
	if h <= 0.0 || h >= 1.0 { return 0.0; }
	let q = (p + drift) / (7200.0 * size);
	let kind = cloud_at(q.xzy * 0.31 + 0.37).x;
	let shape = smoothstep(0.0, 0.12, h) * smoothstep(1.0, mix(0.25, 0.7, kind), h);
	let base = cloud_at(q.xzy * vec3<f32>(1.0, 1.0, 1.6)).x * 0.8 + kind * 0.2;
	var d = sat((base * shape - (1.0 - cover * 0.72) * 0.72) * 4.2);
	if d <= 0.0 || !fine { return d; }
	let wisp = cloud_at((q * 6.3 + drift * 0.00001).xzy).y;
	d = sat(d - mix(wisp, 1.0 - wisp, sat(h * 4.0)) * 0.42 * (1.0 - d));
	return d;
}
fn cloud_phase(c: f32, g: f32) -> f32 { let k = 1.0 + g * g - 2.0 * g * c; return (1.0 - g * g) / (k * sqrt(k)) * 0.0796; }
]], code = [[
	let eye = F.cam.xyz; let far = world_at(uv); let sky = raw_depth(uv) <= 0.0; let seen = select(distance(far, eye), 60000.0, sky);
	let clip = F.world_from_clip * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.001, 1.0); let dir = normalize(clip.xyz / clip.w - eye);
	let drift = wind * time; let L = sun_dir;
	// Where the view enters and leaves the layer above a curved ground.
	let k = max(dot(dir.xz, dir.xz), 1e-5) / 12742000.0;
	let root = vec2<f32>(max(dir.y * dir.y - 4.0 * k * (eye.y - bottom), 0.0), max(dir.y * dir.y - 4.0 * k * (eye.y - top), 0.0));
	var t0 = max((-dir.y + sqrt(root.x)) / (2.0 * k), 0.0); var t1 = max((-dir.y + sqrt(root.y)) / (2.0 * k), 0.0);
	if eye.y > bottom { t0 = 0.0; if eye.y > top && dir.y < 0.0 { t0 = (top - eye.y) / dir.y; t1 = min((bottom - eye.y) / dir.y, 60000.0); } }
	t1 = min(min(t1, t0 + 9000.0), seen);
	var through = 1.0; var light = vec3<f32>(0.0); var dist = 0.0; var hits = 0.0;
	if t1 > t0 && t0 < 48000.0 && (dir.y > -0.02 || eye.y > bottom) {
		let steps = 44.0; let s = (t1 - t0) / steps;
		let c = dot(dir, L); let glow = mix(cloud_phase(c, 0.72), cloud_phase(c, -0.18), 0.45) * 6.0 + 0.32;
		var t = t0 + s * fract(52.9829189 * fract(dot(px, vec2<f32>(0.06711056, 0.00583715))) + frame * 0.61803);
		for (var i = 0; i < 44; i++) {
			let p = eye + dir * t; let h = cloud_level(p, eye, bottom, top); let d = cloud_density(p, h, cover, size, drift, true) * thick;
			if d > 0.003 {
				// How much cloud the sun has to come through.
				var deep = 0.0; var l = 60.0;
				for (var j = 0; j < 5; j++) { let q = p + L * l; deep += cloud_density(q, cloud_level(q, eye, bottom, top), cover, size, drift, j < 2) * l * 0.62; l *= 1.75; }
				let sunny = max(exp(-deep * 0.011 * thick), exp(-deep * 0.0026 * thick) * 0.28) * (1.0 - exp(-d * 9.0)) * 1.25;
				let around = mix(low_light, top_light, sat(h * 1.2)) * (0.32 + 0.5 * h) * mix(1.0, 0.35, storm) * (1.0 + glow * 5.0);
				let one = exp(-d * s * 0.019);
				light += through * (1.0 - one) * (sun_light * sunny * glow * sun_gain * 0.42 + around);
				dist += t * (through - through * one); hits += through - through * one;
				through *= one;
				if through < 0.015 { break; }
			}
			t += s;
		}
	}
	// Far clouds melt into the air in front of them.
	let fade = 1.0 - smoothstep(16000.0, 46000.0, dist / max(hits, 1e-4));
	color = light * fade; alpha = (1.0 - through) * fade;
	if !sky && L.y > 0.03 {
		let up = far + L * ((bottom + (top - bottom) * 0.3 - far.y) / L.y); let d = cloud_density(up, 0.3, cover, size, drift, false) * thick;
		alpha = max(alpha, (1.0 - exp(-d * 2.6)) * shade * (1.0 - alpha));
	}
]] }

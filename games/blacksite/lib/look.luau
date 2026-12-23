-- The body-camera image: wide bulging lens, soft corners, colour fringes, crushed cold grade, sensor noise.
local L = {}
function L.bodycam(o)
	o = o or {}
	world.post("bodycam", { stage = "final", order = 10, uniforms = { bulge = o.bulge or 0.20, soft = o.soft or 1.0, hurt = 0, sat = o.sat or 0.72 }, functions = [[
fn lens(uv: vec2<f32>, k: f32, a: f32) -> vec2<f32> { var q = (uv - 0.5) * vec2<f32>(a, 1.0); let r2 = dot(q, q); let m = 0.25 * (a * a + 1.0); q *= (1.0 + k * r2 * 1.6) / (1.0 + k * m * 1.6); return q / vec2<f32>(a, 1.0) + 0.5; }
]], code = [[
		let a = size.x / size.y; let q = (uv - 0.5) * vec2<f32>(a, 1.0); let r = length(q) / (0.5 * sqrt(a * a + 1.0)); let e = pow(smoothstep(0.55, 1.08, r), 1.6);
		// Resolve, soft focus and fringing in one gather: the blur runs along and across the radius.
		var acc = vec3<f32>(0.0); var w = 0.0; let dir = normalize(q + vec2<f32>(1e-5)); let jit = hash21(px + fract(time) * 61.0);
		for (var i = 0; i < 10; i++) { let t = f32(i) * 2.399 + jit * 6.28; let rr = sqrt((f32(i) + 0.5) / 10.0) * e * 0.0080 * soft; let o = vec2<f32>(cos(t), sin(t)) * rr; let u = uv + o / vec2<f32>(a, 1.0); let f = r * r * 0.0030;
			let cr = scene(lens(u + dir * f / vec2<f32>(a, 1.0), bulge, a)).r; let cg = scene(lens(u, bulge, a)).g; let cb = scene(lens(u - dir * f / vec2<f32>(a, 1.0), bulge, a)).b; acc += vec3<f32>(cr, cg, cb); w += 1.0; }
		var c = acc / w; let l = luma(c); c = mix(vec3<f32>(l), c, sat);
		// Cheap-sensor response: lifted, slightly green blacks and hard-clipping cool highlights.
		c = c * vec3<f32>(0.985, 1.0, 1.02) + vec3<f32>(0.004, 0.006, 0.006) * (1.0 - l); c = mix(c, c * c * (3.0 - 2.0 * c), 0.28);
		c *= 1.0 - pow(r, 2.6) * 0.62; let g = hash21(px * 1.37 + fract(time * 7.1) * 311.0) + hash21(px * 0.71 + fract(time * 3.3) * 97.0) - 1.0; c += g * 0.011 * (1.0 - l * 0.6);
		c = mix(c, vec3<f32>(luma(c) * 0.9 + 0.05, 0.0, 0.0), hurt * smoothstep(0.35, 1.0, r) * 0.8); color = max(c, vec3<f32>(0.0));
]] })
end
return L

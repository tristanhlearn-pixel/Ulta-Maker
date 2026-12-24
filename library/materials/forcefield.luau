-- Energy shield: hexagons, a bright rim, light where it cuts through things, and a ripple where it was hit.
-- On a hit: e:set({ hit = hitPos, hitTime = world.time }).
return { space = "object", blend = "add", side = "double", unlit = true, fog = false, uniforms = { tint = "#3aa8ff", strength = 1, cells = 6, hit = vec3(0, -999, 0), hitTime = -99 }, surface = [[
	let rim = pow(1.0 - abs(dot(c.view, c.wnormal)), 3.0);
	// Hexagons projected from the side the surface faces most.
	let a = abs(c.nrm); let q = select(select(c.pos.xy, c.pos.xz, a.y > a.z), c.pos.zy, a.x > max(a.y, a.z)) * cells;
	let h = hexes(q / 64.0, 64.0); let edge = smoothstep(0.075, 0.02, h.z);
	let pulse = pow(0.5 + 0.5 * sin(time * 1.4 + h.w * TAU), 4.0);
	let touch = smoothstep(0.35, 0.0, behind(c));
	let age = time - hitTime; let d = distance(c.wpos, hit);
	let ring = smoothstep(0.35, 0.0, abs(d - age * 5.0)) * exp(-age * 2.2);
	s.albedo = tint * strength * (rim * 1.3 + edge * (0.35 + ring * 4.0) + pulse * 0.16 + touch * touch * 2.5 + ring * 1.4 + 0.04);
	s.alpha = 1.0;
]] }

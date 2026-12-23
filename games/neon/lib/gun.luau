-- Projectiles for both sides: swept rays, trails, impacts, piercing, chaining.
local G = {} local r = rng(5)
function G.boom(pos, radius, dmg)
	world.fx("explosion", { pos = pos, scale = radius / 3.2 }) world.sound("explosion", { pos = pos, volume = 0.9, vary = 0.12 }) world.explode(pos, radius, 9) world.camera.shake(clamp(radius / 8, 0.2, 0.7))
	for _, e in world.near(pos, radius, "foe") do e:send("hurt", dmg * remap(e.pos:dist(pos), 0, radius, 1, 0.35), (e.pos - pos):flat():unit() * 6) end
end
-- o: { team, dmg, speed, color, pierce, arc, width, ignore, base }. `base` is where the shooter's body is:
-- the first sweep starts there, so an enemy pressed against the muzzle is still hit.
function G.shoot(from, dir, o)
	local b = world.spawn({ name = "round", pos = from }) world.trail(b, { width = o.width or 0.09, endWidth = 0.01, life = o.life or 0.085, color = o.color, material = "bolt" })
	local left, gone, struck = o.pierce or 0, 0, {}
	b.fly = world.onUpdate(function(dt)
		if not b.alive then return false end local step = (o.speed or 62) * dt local p = b.pos
		local h if o.base then local q = vec3(o.base.x, from.y, o.base.z) h = world.ray(q, dir, (from - q):length() + 0.1, { ignore = o.ignore, radius = o.fat or 0.12 }) o.base = nil end
		h = h or world.ray(p, dir, step, { ignore = o.ignore, radius = o.fat or 0.12 })
		if h then
			local e = h.entity
			if e and e.alive and (if o.team == "hero" then e:has("foe") else e:has("player")) then
				if not struck[e] then struck[e] = true e:send("hurt", o.dmg, dir * 2.4) world.fx("spark_hit", { pos = h.pos, dir = -dir, uniforms = nil }) world.sound("zap", { pos = h.pos, volume = 0.35, vary = 0.2 })
					-- The target may be gone after the hit, so the arc hops between remembered places.
					local at = h.pos for _ = 1, o.arc or 0 do local nx for _, f in world.near(at, 5.5, "foe") do if not struck[f] then nx = f break end end if not nx then break end struck[nx] = true local to = nx.pos + vec3(0, if nx.name == "seeker" then 0 else 1, 0) local z = world.spawn({ name = "arc", pos = at }) world.trail(z, { width = 0.06, life = 0.1, color = "#a6f4ff", material = "bolt" }) world.tween(z, { pos = to }, 0.05, "linear", function() if z.alive then z:destroy() end end) nx:send("hurt", o.dmg * 0.6, dir) at = to end
					if left <= 0 then b:destroy() return false end left -= 1 end
			elseif not (e and e:has("foe")) then world.fx("spark_hit", { pos = h.pos + h.normal * 0.03, dir = (h.normal * 1.2 + dir * -0.4):unit() }) if e and e:has("prop") and e.vel then pcall(function() e:impulse(dir * 26 + vec3(0, 6, 0), h.pos) end) end b:destroy() return false end
		end
		b.pos = p + dir * step gone += step if gone > 46 then b:destroy() return false end
	end)
	return b
end
return G

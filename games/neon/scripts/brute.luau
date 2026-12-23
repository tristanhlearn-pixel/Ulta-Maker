-- Riot unit: stomps in, telegraphs a charge with a floor marker, then volleys rockets.
local G = require("gun")
return {
	params = { hp = 2200, speed = 2.7 },
	start = function(self) self.t = 2.4 self.mode = "walk" self.r = rng(12) self.max = self.hp self.agent = world.grid and world.grid:agent({ arrive = 2 }) self.entity:play("walk") self.stride = 0 end,
	update = function(self, dt)
		local e, p = self.entity, world.find("player") if not p or self.gone then return end local d = (p.pos - e.pos):flat() self.t -= dt local v = vec3(0, 0, 0)
		if self.mode == "walk" then v = (if d:length() > 7 and self.agent then self.agent:step(e, p.pos, dt) else d:unit()) * self.speed e.rot = vec3(0, dampAngle(e.rot.y, d:yaw(), 3.5, dt), 0) if self.t <= 0 then if self.r:chance(0.5) and d:length() < 18 then self.mode, self.t = "wind", 0.9 self.dir = d:unit() self.mark = world.spawn({ name = "mark", model = geo.plane(2.4, 17), material = "#ff3a1f glow=2.5 alpha=0.35", pos = e.pos + self.dir * 8.5 + vec3(0, 0.02, 0), rot = vec3(0, self.dir:yaw(), 0), shadows = false }) world.sound("charge", { pos = e.pos, pitch = 0.5 }) else self.mode, self.t, self.n = "volley", 0.2, 6 end end
		elseif self.mode == "wind" then e.rot = vec3(0, dampAngle(e.rot.y, self.dir:yaw(), 12, dt), 0) if self.t <= 0 then self.mode, self.t, self.did = "charge", 0.75, false world.sound("dash", { pos = e.pos, pitch = 0.5 }) end
		elseif self.mode == "charge" then v = self.dir * 21 world.camera.shake(0.05) if not self.did and d:length() < 2.3 then self.did = true p:send("hurt", 34, self.dir * 5) end if self.t <= 0 then self.mode, self.t = "walk", 2.2 if self.mark.alive then self.mark:destroy() end end
		else e.rot = vec3(0, dampAngle(e.rot.y, d:yaw(), 6, dt), 0) if self.t <= 0 then self.n -= 1 self.t = 0.17 local m = e:toWorld(vec3((if self.n % 2 == 0 then 0.43 else -0.43), 1.52, -0.3)) G.shoot(m, quat(vec3(0, self.r:range(-13, 13), 0)) * (p.pos + vec3(0, 0.9, 0) - m):unit(), { team = "foe", dmg = 13, speed = 17, color = "#ff8a2a", width = 0.26, fat = 0.22, life = 0.25, ignore = e }) world.fx("muzzle_blue", { pos = m, dir = e.forward }) world.sound("zap", { pos = m, pitch = 0.5 }) if self.n <= 0 then self.mode, self.t = "walk", 2.6 end end end
		e:walk(v, { step = 0.5 }) self.stride += v:length() * dt if self.stride > 2.2 then self.stride = 0 world.sound("stomp", { pos = e.pos }) world.camera.shake(0.09) end
	end,
	hurt = function(self, n) if self.gone then return end self.hp -= n local e = self.entity e:set("emissive", vec3(1, 1, 1) * 0.25) world.after(0.05, function() if e.alive then e:set("emissive", vec3(0, 0, 0)) end end) if self.hp <= 0 then self.gone = true if self.mark and self.mark.alive then self.mark:destroy() end world.emit("dead", e, 400, "brute") e:untag("foe") world.timeScale(0.25) world.after(0.35, function() world.timeScale(1) end) G.boom(e.pos + vec3(0, 1.4, 0), 6.5, 200) world.shatter(e, { pieces = 26, power = 9, life = 6, inner = "#ff6a1f glow=3" }) end end,
}

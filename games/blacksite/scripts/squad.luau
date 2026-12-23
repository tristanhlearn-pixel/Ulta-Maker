-- Squadmate: walks the route ahead of the player, waits when they lag, takes a knee, returns fire.
local Body, combat = require("body"), require("combat")
return {
	params = { route = false, offset = vec3(0, 0, 0), lead = 9 },
	start = function(self) local e = self.entity self.body = Body.new(e) self.leg = 1 self.r = rng(e.id % 997 + 5) self.next = 1 self.think = 0 e:tag("blue", "flesh") end,
	update = function(self, dt)
		local e, p = self.entity, world.all("player")[1] if not p then return end
		self.think -= dt
		if self.think <= 0 then self.think = 0.25 self.foe = nil local bd = 70 local eye = e.pos + vec3(0, 1.4, 0) for _, h in world.all("hostile") do local d = h.pos + vec3(0, 1.1, 0) - eye local l = d:length() local sc = h:getScript("hostile") if l < bd and sc and sc.state ~= "calm" then local q = world.ray(eye, d, l - 0.4, { ignore = e }) if not q or q.entity == h then self.foe, bd = h, l self.hot = world.time end end end end
		local vel, aim, crouch, pitch = vec3(0, 0, 0), 0, 0, 0 local fight = self.hot and world.time - self.hot < 2.5
		-- Too far back to help: close up on the player between bursts.
		local behind = (e.pos - p.pos):flat():length() if fight and behind > 13 and (not self.foe or self.foe.pos:dist(e.pos) > 24) then fight = false end
		if fight then
			aim = 1 crouch = 0.95
			if self.foe and self.foe.alive then local d = self.foe.pos - e.pos e.rot = vec3(0, dampAngle(e.rot.y, d:yaw(), 7, dt), 0) pitch = math.deg(math.atan2(d.y, math.max(1, d:flat():length()))) self.next -= dt
				if self.next <= 0 and self.body.aim > 0.85 then self.shots = (self.shots or 3) - 1 self.next = if self.shots > 0 then 0.11 else self.r:range(0.8, 2.2) if self.shots <= 0 then self.shots = self.r:int(2, 4) end
					local m = self.body:muzzle() combat.fire(m, (self.foe.pos + vec3(0, 1.1, 0) - m):unit(), { ignore = e, spread = 1.9, damage = 15, team = "blue", tracer = m }) world.fx("muzzle", { pos = m, dir = self.body.gun.forward }) world.sound("carbine_far", { pos = m, vary = 0.08 }) self.body.kick = 1 end end
		elseif self.route and self.route[self.leg] then
			local g = self.route[self.leg] + self.offset local d = (g - e.pos):flat() local gap = p.pos:flat():dist(e.pos:flat()) local ahead = (p.pos - e.pos):flat():dot(d:unit()) < 0
			if d:length() < 1.2 then self.leg += 1 elseif not (ahead and gap > self.lead + 5) then vel = d:unit() * (if not ahead then 4.4 elseif gap > self.lead then 1.0 else 2.1) else crouch = 0.95 end
			if vel:length() > 0.1 then e.rot = vec3(0, dampAngle(e.rot.y, vel:yaw(), 5, dt), 0) end
		else crouch = 0.95 end
		self.v = (self.v or vel):lerp(vel, 1 - math.exp(-5 * dt)) e:walk(self.v, {}) self.body:step({ vel = self.v, aim = aim, crouch = crouch, pitch = pitch }, dt)
	end,
	hurt = function(self) end,
}

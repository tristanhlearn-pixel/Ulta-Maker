-- Enemy rifleman: patrols, notices sounds and sight, talks himself into cover, shoots in bursts, dies as a ragdoll.
local Body, combat = require("body"), require("combat")
return {
	params = { hp = 100, sight = 62, view = 65, route = false, skill = 0.5 },
	start = function(self)
		local e = self.entity
		self.body = Body.new(e) self.r = rng(e.id % 9973 + 11) self.home = e.pos self.state = "calm" self.wary, self.burst, self.next, self.think = 0, 0, 0, self.r:range(0, 0.3) self.leg = 1
		e:tag("flesh", "hostile")
		self.ear = world.on("shot", function(from, team) if not self.gone and team == "blue" and e.alive and e.pos:dist(from) < 85 then self.last = from self.wary = math.max(self.wary, 0.7) end end)
	end,
	stop = function(self) if self.ear then world.off("shot", self.ear) end end,
	-- Closest visible opponent.
	look = function(self)
		local e = self.entity local eye = e.pos + vec3(0, 1.55 - (self.body.drop or 0), 0) local best, bd
		for _, t in world.all("blue") do
			local d = t.pos + vec3(0, 1.15, 0) - eye local l = d:length()
			if l < self.sight and (self.state ~= "calm" or e.forward:angle(d) < self.view) and (not bd or l < bd) then local h = world.ray(eye, d, l - 0.5, { ignore = e }) if not h or h.entity == t then best, bd = t, l end end
		end
		return best, bd
	end,
	-- A nearby spot with something solid between it and the threat.
	cover = function(self, threat)
		local e, best, score = self.entity, nil, -1e9
		for i = 1, 14 do
			local p = e.pos + self.r:inCircle(13) if world.ground then p = world.ground:snap(p, 0) elseif world.grid then p = world.grid:random(e.pos, 13) or p end
			local d = threat + vec3(0, 1.4, 0) - (p + vec3(0, 0.8, 0)) local h = world.ray(p + vec3(0, 0.8, 0), d, 2.2, { ignore = e, radius = 0.05 })
			local s = (if h then 9 else 0) - p:dist(e.pos) * 0.45 - math.abs(p:dist(threat) - 26) * 0.18
			if s > score then best, score = p, s end
		end
		return best
	end,
	update = function(self, dt)
		if self.gone then return end
		local e, r = self.entity, self.r
		self.think -= dt
		if self.think <= 0 then
			self.think = 0.18 self.target, self.range = self:look()
			if self.target then self.last = self.target.pos self.seen = world.time self.wary = math.min(1.2, self.wary + 0.18 * (1.3 - self.range / self.sight) * 2.2) end
			if self.state == "calm" and self.wary > 0.6 then self.state = "fight" self.react = r:range(0.35, 0.85) self.goal = self:cover(self.last) world.emit("contact", e) end
			if self.state == "fight" and world.time - (self.seen or 0) > 7 and self.last then self.goal = self.last + r:inCircle(5) self.push = true end
		end
		self.wary = math.max(0, self.wary - dt * 0.05)
		local vel, aim, pitch, crouch = vec3(0, 0, 0), 0, 0, 0
		if self.state == "calm" then
			if self.route then local p = self.home + self.route[self.leg] if e.pos:flat():dist(p:flat()) < 0.7 then self.pause = (self.pause or r:range(2, 5)) - dt if self.pause <= 0 then self.pause = nil self.leg = self.leg % #self.route + 1 end else vel = (p - e.pos):flat():unit() * 1.25 end end
			if vel:length() > 0.1 then e.rot = vec3(0, dampAngle(e.rot.y, vel:yaw(), 4, dt), 0) end
		else
			aim = 1 self.react = math.max(0, (self.react or 0) - dt)
			if self.goal then local d = (self.goal - e.pos):flat() if d:length() > 0.6 then
				-- Indoors, walls make the straight line useless; follow the walkable grid.
				local way = d:unit() if world.grid then self.agent = self.agent or world.grid:agent({ avoid = "hostile", arrive = 0.5 }) way = self.agent:step(e, self.goal, dt) if self.agent:arrived(e) then self.goal = e.pos end end
				vel = way * (if self.push then 1.7 else 3.9) aim = if self.push then 1 else 0.35 else self.goal, self.push = nil, false self.hold = r:range(3, 7) end
			else self.hold = (self.hold or 3) - dt crouch = if self.burst > 0 or r:next() < 0.5 then 0.35 else 0.8 crouch = if (world.time * 0.37 + e.id % 7) % 2 < 1.1 then 0.9 else 0.1 if self.hold <= 0 then self.goal = self:cover(self.last or e.pos) end end
			local look = (self.last or e.pos + e.forward) - e.pos
			if aim > 0.6 or self.target then e.rot = vec3(0, dampAngle(e.rot.y, look:yaw(), 7, dt), 0) pitch = math.deg(math.atan2(look.y, math.max(look:flat():length(), 1))) elseif vel:length() > 0.1 then e.rot = vec3(0, dampAngle(e.rot.y, vel:yaw(), 8, dt), 0) end
			-- Fire control: short bursts that tighten the longer a target stays in the open.
			self.next -= dt
			if self.target and self.target.alive and self.react <= 0 and self.body.aim > 0.8 and crouch < 0.6 then
				self.steady = math.min(1, (self.steady or 0) + dt * 0.16)
				if self.next <= 0 then
					if self.burst <= 0 then self.burst = r:int(2, 5) end
					self.burst -= 1 self.next = if self.burst > 0 then 0.088 else r:range(0.7, 1.9)
					local m = self.body:muzzle() local at = self.target.pos + vec3(0, 1.15, 0)
					combat.fire(m, (at - m):unit(), { ignore = e, spread = lerp(3.4, 1.1, self.steady) * lerp(1.3, 0.7, self.skill), damage = 22, team = "red", tracer = if self.burst % 2 == 0 then m else nil })
					world.fx("muzzle", { pos = m, dir = self.body.gun.forward }) world.sound("carbine_far", { pos = m, vary = 0.08, volume = 0.9 }) self.body.kick = 1
				end
			else self.steady = math.max(0, (self.steady or 0) - dt * 0.5) end
		end
		self.stagger = math.max(0, (self.stagger or 0) - dt * 2.4) vel *= 1 - self.stagger * 0.8
		e:walk(vel, {}) self.body:step({ vel = vel, aim = aim * (1 - self.stagger * 0.6), pitch = pitch, crouch = crouch }, dt)
	end,
	hurt = function(self, dmg, at, dir, team)
		if self.gone or team == "red" then return end
		local e = self.entity local up = at.y - e.pos.y
		if up > 1.55 then dmg *= 4 elseif up < 0.85 then dmg *= 0.6 end
		self.hp -= dmg self.stagger = 1 self.wary = 1.2 if self.state == "calm" then self.state = "fight" self.react = 0.6 self.goal = self:cover(at - dir * 20) end self.last = self.last or at - dir * 25
		world.sound("thud", { pos = at, volume = 0.7, pitch = 1.3, vary = 0.2 })
		if self.hp <= 0 then self.gone = true self.body:drop_gun(dir * 3) e:untag("hostile") e:untag("flesh") e:ragdoll(dir * (if up > 1.55 then 2.2 else 3.4) + vec3(0, 0.6, 0)) world.emit("kill", e) world.after(40, function() if e.alive then e:destroy() end end) end
	end,
}

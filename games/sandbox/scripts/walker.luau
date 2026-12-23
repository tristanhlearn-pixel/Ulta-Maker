-- Follows a target around obstacles using the nav grid.
return {
	params = { speed = 3 },
	start = function(self) self.entity:play("idle") end,
	update = function(self, dt)
		if not self.agent then if not world.navgrid then return end self.agent = world.navgrid:agent({ avoid = "npc" }) end
		local e = self.entity
		local dir = self.agent:step(e, world.find("target").pos, dt)
		local sp = dir:length()
		e:walk(dir * self.speed)
		if sp > 0.1 then e.rot = vec3(0, dampAngle(e.rot.y, dir:yaw(), 10, dt), 0) end
		e:blend({ idle = 1 - math.min(sp, 1), walk = math.min(sp, 1) })
	end,
}

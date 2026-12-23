return {
	params = { walk = 1.9, run = 5.6 },
	update = function(self, dt)
		local e = self.entity local want = quat(vec3(0, world.camera.yaw or 0, 0)) * input.move() local speed = if input.down("sprint") then self.run else self.walk
		self.v = (self.v or want):lerp(want * speed, 1 - math.exp(-8 * dt)) self.ground = e:walk(self.v, { jump = if input.pressed("jump") and self.ground then 6.5 else nil })
		local s = self.v:flat():length() if s > 0.2 then e.rot = vec3(0, dampAngle(e.rot.y, self.v:yaw(), 9, dt), 0) end
		local w, r = clamp(s / self.walk, 0, 1), smoothstep(self.walk, self.run, s) e:blend(if self.ground then { idle = 1 - w, walk = w * (1 - r), run = w * r, jump = 0 } else { jump = 1, idle = 0, walk = 0, run = 0 })
	end,
}

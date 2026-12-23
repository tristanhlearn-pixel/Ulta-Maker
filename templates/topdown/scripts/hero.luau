-- Move with WASD, face the cursor, hold the mouse to fire.
return {
	params = { speed = 5.5 },
	start = function(self) self.cool = 0 end,
	update = function(self, dt)
		local e = self.entity local mv = input.move() * self.speed e:walk(mv, {})
		local at = input.cursorOn(e.pos.y + 1) if at then e.rot = vec3(0, dampAngle(e.rot.y, (at - e.pos):flat():yaw(), 18, dt), 0) end
		local m = clamp(mv:length() / self.speed, 0, 1) e:blend({ idle = 1 - m, run = m })
		self.cool -= dt
		if input.down("fire") and self.cool <= 0 then
			self.cool = 0.12 local from = e.pos + vec3(0, 1.2, 0) + e.forward * 0.6 world.sound("shot", { pos = from, volume = 0.6, vary = 0.1 })
			local h = world.ray(from, e.forward, 60, { ignore = e }) local b = world.spawn({ name = "bullet", pos = from }) world.trail(b, { width = 0.07, endWidth = 0.02, life = 0.12, color = "#ffd27a" })
			world.tween(b, { pos = if h then h.pos else from + e.forward * 60 }, (if h then h.dist else 60) / 90, "linear", function() if b.alive then b:destroy() end end)
		end
	end,
}

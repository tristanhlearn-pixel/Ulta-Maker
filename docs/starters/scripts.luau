-- Bobs and turns. The params show up in the editor and can be set per object.
return {
	params = { height = 0.25, speed = 2, turn = 60 },
	start = function(self) self.from = self.entity.pos end,
	update = function(self, dt)
		self.entity.pos = self.from + vec3(0, math.sin(world.time * self.speed) * self.height, 0)
		self.entity.rot += vec3(0, self.turn * dt, 0)
	end,
}

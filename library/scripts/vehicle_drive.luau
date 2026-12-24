-- Makes its entity a four-wheeled car the player drives. `player = false` leaves the driving to other code.
return {
	params = { player = true, power = 11, topSpeed = 38, grip = 1.2, radius = 0.38 },
	start = function(self)
		local r = self.radius
		self.car = world.vehicle(self.entity, {
			wheel = "wheel", travel = 0.34, power = self.power, topSpeed = self.topSpeed, grip = self.grip,
			axles = { { pos = vec3(0.86, 0.42, -1.25), radius = r, steer = 34, drive = true }, { pos = vec3(0.88, 0.42, 1.12), radius = r, drive = true, handbrake = true } },
		})
	end,
	update = function(self, dt)
		if not self.player then return end
		local m = input.move()
		self.car:drive({ throttle = -m.z, steer = -m.x, handbrake = input.down("Space") })
	end,
}

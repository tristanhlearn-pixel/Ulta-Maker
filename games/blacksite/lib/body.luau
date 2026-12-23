-- Third-person soldier: carries a rifle on the chest, plants both hands on it, and blends its gait.
local B = {} B.__index = B
local LOW = { pos = vec3(0.045, -0.035, -0.300), rot = vec3(-30, 30, -14) }
local UP = { pos = vec3(0.088, 0.128, -0.330), rot = vec3(0, 0, 0) }
function B.new(e, params)
	local s = setmetatable({ e = e, aim = 0, pitch = 0, crouch = 0, speed = 0, kick = 0, t = rng(e.id % 1000 + 3):range(0, 9) }, B)
	s.gun = world.spawn({ name = "rifle", model = "rifle_world", parent = e:bone("chest"), pos = LOW.pos, rot = LOW.rot })
	e:play("idle")
	return s
end
function B:muzzle() return self.gun:toWorld(vec3(0, 0, -0.55)) end
-- want: { aim = 0..1, pitch, crouch = 0..1, vel = vec3 }
function B:step(want, dt)
	local e = self.e self.t += dt
	self.aim = damp(self.aim, want.aim or 0, 8, dt) self.pitch = damp(self.pitch, want.pitch or 0, 10, dt) self.crouch = damp(self.crouch, want.crouch or 0, 6, dt) self.kick = damp(self.kick, 0, 16, dt)
	local v = (want.vel or vec3(0, 0, 0)):flat():length() self.speed = damp(self.speed, v, 8, dt)
	local w, r = clamp(self.speed / 1.5, 0, 1), smoothstep(2.4, 4.2, self.speed)
	e:blend({ idle = 1 - w, walk = w * (1 - r), run = w * r })
	local k = self.crouch
	e:turnBone("hips", vec3(-6 * w - 10 * k, 0, 0)) e:turnBone("thighL", vec3(74 * k, 0, 0)) e:turnBone("shinL", vec3(-104 * k, 0, 0)) e:turnBone("thighR", vec3(26 * k, 0, 0)) e:turnBone("shinR", vec3(-112 * k, 0, 0)) e:turnBone("footR", vec3(60 * k, 0, 0)) e:turnBone("footL", vec3(30 * k, 0, 0))
	self.drop = k * 0.42
	e:turnBone("spine", vec3(self.pitch * 0.5 * self.aim - 7 * self.aim - 6, 0, 0)) e:turnBone("chest", vec3(self.pitch * 0.5 * self.aim, -8 * self.aim, 0)) e:turnBone("head", vec3(8 - 4 * self.aim, 8 * self.aim + (1 - self.aim) * noise.perlin(vec3(self.t * 0.35, 2, 0)) * 34, -7 * self.aim))
	local a = smoothstep(0, 1, self.aim)
	self.gun.pos = LOW.pos:lerp(UP.pos, a) + vec3(0, 0, self.kick * 0.03) self.gun.rot = LOW.rot:lerp(UP.rot, a) + vec3(noise.perlin(vec3(self.t, 0, 0)) * 1.5 + self.kick * 2, 8 * a + noise.perlin(vec3(0, self.t, 0)) * 1.5, 0)
	e:ik("handR", { target = self.gun:toWorld(vec3(0.030, -0.060, 0.130)), pole = e:toWorld(vec3(0.55, 0.85, 0.25)) })
	e:ik("handL", { target = self.gun:toWorld(vec3(-0.040, -0.085, -0.205)), pole = e:toWorld(vec3(-0.45, 0.75, -0.10)) })
end
function B:drop_gun(push)
	local g = self.gun if not g.alive then return end
	local p, q = g.worldPos, g.worldQuat g:detach() g.pos = p g.quat = q g:body({ type = "dynamic", shape = "box", mass = 3.4 }) g.vel = (push or vec3(0, 0, 0)) * 0.4 + vec3(0, 1, 0)
	world.after(25, function() if g.alive then g:destroy() end end)
end
return B

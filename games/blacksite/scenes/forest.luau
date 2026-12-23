-- Approach: a pine forest three weeks after the fire, at sunrise.
local look = require("look")
return {
	env = {
		sky = "painted", top = "#9fb0bd", horizon = "#dfe3e4", ground = "#6b6a68", clouds = 0.25, cloudColor = "#e8e9ea",
		sunElevation = 9, sunAzimuth = 52, sun = 0.95, sunColor = "#ffb47a", sunSoftness = 1.5, ambient = 1.35, shadowDistance = 60, cascades = 3,
		fog = 0.017, fogColor = "#c3cbd0", fogSun = 0.9, exposure = 1.25, contrast = 1.16, saturation = 0.9, bloom = 0.16, ao = 1, aa = "taa", chroma = 0, vignette = 0, grain = 0,
	},
	terrain = "burnt",
	build = function(world)
		look.bodycam()
		world.camera.pos = world.ground:snap(vec3(0, 0, 0), 1.65) world.camera.lens({ fov = 74, near = 0.02 })
		local gun = world.spawn({ name = "gun", model = "rifle", parent = world.camera, pos = vec3(0.128, -0.082, -0.205), rot = vec3(15, 25, -9) })
		local arms = world.spawn({ name = "arms", model = "fp_arms", parent = gun }) arms:part("magHand").visible = false
	end,
}

-- Ready-made moods for world.env({ preset = "dusk", ... }). Anything given alongside overrides them.
return {
	day = { sky = "painted", sunElevation = 48, sunAzimuth = 40, clouds = 0.4, fog = 0.0015, fogColor = "#b9cbd8" },
	morning = { sky = "painted", sunElevation = 14, sunAzimuth = 80, sunColor = "#ffd0a0", top = "#4d7fb5", horizon = "#e8cfae", clouds = 0.35, cloudColor = "#fbe6cf", fog = 0.006, fogColor = "#d3c9ba", fogSun = 0.7 },
	dusk = { sky = "painted", sunElevation = 6, sunAzimuth = 250, sunColor = "#ff9a5c", top = "#27325e", horizon = "#e3875a", clouds = 0.5, cloudColor = "#e8a78c", fog = 0.004, fogColor = "#b97e66", fogSun = 0.8, exposure = 0.4 },
	overcast = { sky = "painted", sunElevation = 50, sun = 0.25, sunSoftness = 6, top = "#8d99a3", horizon = "#c3c9cc", clouds = 0.95, cloudColor = "#c9cdd0", fog = 0.006, fogColor = "#b6bdc1", ambient = 1.2, exposure = 0.5 },
	night = { sky = "painted", sunElevation = 38, sunAzimuth = 200, sun = 0.03, sunColor = "#9db8ff", top = "#050914", horizon = "#111a2c", ground = "#07090d", clouds = 0.2, cloudColor = "#1b2436", stars = 1, fog = 0.006, fogColor = "#0d1420", ambient = 0.9, exposure = 1.6, contrast = 1.05 },
	storm = { sky = "painted", sunElevation = 40, sun = 0.12, sunSoftness = 8, top = "#39424b", horizon = "#6d777d", clouds = 1, cloudColor = "#59626a", fog = 0.014, fogColor = "#5f696f", ambient = 1.1, exposure = 0.7, saturation = 0.85 },
	interior = { sky = "#07080a", sun = 0, ambient = 0.25, fog = 0.008, fogColor = "#0c0e11", exposure = 0.8 },
	space = { sky = "painted", sunElevation = 25, sunAzimuth = 60, sun = 1.2, top = "#010206", horizon = "#02030a", ground = "#010105", clouds = 0, stars = 1.4, ambient = 0.35, fog = 0 },
}

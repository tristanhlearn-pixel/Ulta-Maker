-- A prefab is everything world.spawn takes: here a crate that can be pushed and broken.
return {
	model = geo.box(0.8, 0.8, 0.8, { bevel = 0.03 }):masks(), material = "#a87846 rough=0.75",
	body = { type = "dynamic", mass = 18 },
	tags = { "crate" },
	onHit = function(e, other, speed) if speed > 9 then world.shatter(e, { pieces = 12 }) end end,
}

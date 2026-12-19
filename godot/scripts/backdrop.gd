extends Control
## 墨夜远山背景：主菜单与建角界面共用的宣纸/墨色底图。

const DhxTheme = preload("res://scripts/theme.gd")

func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	resized.connect(queue_redraw)

func _draw() -> void:
	var w := size.x
	var h := size.y
	if w <= 1.0 or h <= 1.0:
		return
	# 墨色夜空渐变（分带绘制）
	var top := Color(0.050, 0.058, 0.072)
	var mid := Color(0.080, 0.086, 0.094)
	var bottom := Color(0.120, 0.108, 0.086)
	var bands := 28
	for i in bands:
		var t := float(i) / float(bands - 1)
		var c: Color
		if t < 0.5:
			c = top.lerp(mid, t * 2.0)
		else:
			c = mid.lerp(bottom, (t - 0.5) * 2.0)
		draw_rect(Rect2(0.0, h * float(i) / float(bands), w, h / float(bands) + 1.0), c)

	# 玉色孤月
	var moon_c := Vector2(w * 0.80, h * 0.19)
	var moon_r := minf(w, h) * 0.075
	draw_circle(moon_c, moon_r * 2.1, Color(0.373, 0.659, 0.541, 0.05))
	draw_circle(moon_c, moon_r * 1.45, Color(0.373, 0.659, 0.541, 0.09))
	draw_circle(moon_c, moon_r, Color(0.800, 0.860, 0.740, 0.88))
	draw_arc(moon_c, moon_r, 0.0, TAU, 56, Color(0.914, 0.757, 0.412, 0.55), 2.0, true)

	# 层叠远山
	_mountain_layer(w, h, 0.58, 0.11, Color(0.100, 0.120, 0.130, 0.90), 11)
	_mountain_layer(w, h, 0.69, 0.14, Color(0.072, 0.088, 0.096, 0.95), 23)
	_mountain_layer(w, h, 0.82, 0.10, Color(0.046, 0.056, 0.064, 1.0), 37)

	# 雾带
	draw_rect(Rect2(0.0, h * 0.635, w, h * 0.028), Color(0.750, 0.720, 0.620, 0.045))
	draw_rect(Rect2(0.0, h * 0.735, w, h * 0.022), Color(0.750, 0.720, 0.620, 0.035))

	# 宣纸颗粒
	var rng := RandomNumberGenerator.new()
	rng.seed = 20261219
	for i in 160:
		var p := Vector2(rng.randf() * w, rng.randf() * h)
		draw_circle(p, rng.randf_range(0.6, 1.7), Color(0.900, 0.850, 0.700, rng.randf_range(0.02, 0.07)))

	# 古铜饰边
	draw_rect(Rect2(10.0, 10.0, w - 20.0, h - 20.0), DhxTheme.BRONZE_DIM, false, 2.0)
	draw_rect(Rect2(16.0, 16.0, w - 32.0, h - 32.0), Color(0.725, 0.541, 0.290, 0.28), false, 1.0)
	for corner in [Vector2(10.0, 10.0), Vector2(w - 10.0, 10.0), Vector2(10.0, h - 10.0), Vector2(w - 10.0, h - 10.0)]:
		draw_circle(corner, 4.5, DhxTheme.BRONZE)
		draw_circle(corner, 2.0, DhxTheme.JADE_BRIGHT)

func _mountain_layer(w: float, h: float, base_frac: float, amp_frac: float, color: Color, seed_value: int) -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = seed_value
	var pts := PackedVector2Array()
	pts.append(Vector2(0.0, h))
	var steps := 14
	var prev := rng.randf_range(0.25, 0.75)
	for i in steps + 1:
		var t := float(i) / float(steps)
		var target := rng.randf_range(0.08, 1.0)
		prev = lerpf(prev, target, 0.55)
		pts.append(Vector2(w * t, h * (base_frac - amp_frac * prev)))
	pts.append(Vector2(w, h))
	draw_colored_polygon(pts, color)

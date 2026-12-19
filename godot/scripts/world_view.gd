extends Control
## 世界渲染：地形（tiles+legend）、实体、玩家、投射物、掉落、预警与飘字。
## 全部以 _draw 自绘；怪物贴图缺失时自动回退为形状绘制。

const DhxTheme = preload("res://scripts/theme.gd")

const TILE_PX := 32.0
const SUB_PER_PX := 1000.0 / 32.0
const SPRITE_DIR := "res://assets/third_party/pixel-srpg-forge/monster/monster/"

var map_data: Dictionary = {}
var view: Dictionary = {}
var tiles: Array = []
var legend: Dictionary = {}
var map_w := 0
var map_h := 0

var _camera := Vector2.ZERO
var _camera_init := false
var _time := 0.0
var _mouse_world := Vector2.ZERO
var _has_mouse := false
var _floaters: Array = []
var _effects: Array = []
var _entity_flash: Dictionary = {}
var _font: Font

var _tex_wolf: Texture2D
var _tex_vine: Texture2D
var _tex_shade: Texture2D
var _tex_boss: Texture2D
var _tex_loaded := false

func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	clip_contents = true
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_font = get_theme_default_font()
	if _font == null:
		_font = ThemeDB.fallback_font
	_load_textures()
	set_process(true)

func _load_textures() -> void:
	if _tex_loaded:
		return
	_tex_loaded = true
	_tex_wolf = _try_load(SPRITE_DIR + "Rino/Idle (52x34).png")
	_tex_vine = _try_load(SPRITE_DIR + "Plant/Idle (44x42).png")
	_tex_shade = _try_load(SPRITE_DIR + "Ghost/Idle (44x30).png")
	_tex_boss = _tex_wolf

func _try_load(path: String) -> Texture2D:
	if not ResourceLoader.exists(path):
		return null
	var res: Resource = load(path)
	if res is Texture2D:
		return res as Texture2D
	return null

# ---------------------------------------------------------------------------
# 外部接口
# ---------------------------------------------------------------------------

func set_map(data: Dictionary) -> void:
	map_data = data
	tiles = data.get("tiles", [])
	legend = data.get("legend", {})
	map_w = int(data.get("width", 0))
	map_h = int(data.get("height", 0))
	_camera_init = false
	reset_transients()
	queue_redraw()

func reset_transients() -> void:
	_floaters.clear()
	_effects.clear()
	_entity_flash.clear()

func update_view(v: Dictionary) -> void:
	view = v
	queue_redraw()

func set_mouse_world(world_px: Vector2, visible: bool) -> void:
	_mouse_world = world_px
	_has_mouse = visible

func screen_to_world_px(screen_pos: Vector2) -> Vector2:
	return screen_pos + _camera

func add_floater(world_px: Vector2, text: String, color: Color, big: bool = false) -> void:
	if _floaters.size() > 48:
		_floaters.pop_front()
	var ttl := 1.05
	_floaters.append({
		"pos": world_px + Vector2(randf_range(-8.0, 8.0), -8.0),
		"text": text,
		"color": color,
		"ttl": ttl,
		"max_ttl": ttl,
		"big": big,
	})

func add_warn_ping(world_px: Vector2, radius_px: float, _shape: String) -> void:
	_effects.append({
		"kind": "ping",
		"pos": world_px,
		"radius": maxf(radius_px, 24.0),
		"ttl": 0.32,
		"max_ttl": 0.32,
	})

func add_explosion(world_px: Vector2, radius_px: float, ttl: float = 0.55) -> void:
	_effects.append({
		"kind": "explosion",
		"pos": world_px,
		"radius": maxf(radius_px, 28.0),
		"ttl": ttl,
		"max_ttl": ttl,
	})

func flash_entity(id: int) -> void:
	_entity_flash[id] = 0.18

func _process(delta: float) -> void:
	_time += delta
	if map_w > 0:
		var p := _player_pos_px()
		var target := _clamp_camera(p - size * 0.5)
		if not _camera_init:
			_camera = target
			_camera_init = true
		else:
			_camera = _camera.lerp(target, clampf(delta * 9.0, 0.0, 1.0))
	var i := 0
	while i < _floaters.size():
		var f: Dictionary = _floaters[i]
		f["ttl"] = float(f["ttl"]) - delta
		f["pos"] = (f["pos"] as Vector2) + Vector2(0.0, -26.0 * delta)
		if float(f["ttl"]) <= 0.0:
			_floaters.remove_at(i)
		else:
			i += 1
	i = 0
	while i < _effects.size():
		var e: Dictionary = _effects[i]
		e["ttl"] = float(e["ttl"]) - delta
		if float(e["ttl"]) <= 0.0:
			_effects.remove_at(i)
		else:
			i += 1
	for k in _entity_flash.keys():
		var left := float(_entity_flash[k]) - delta
		if left <= 0.0:
			_entity_flash.erase(k)
		else:
			_entity_flash[k] = left
	queue_redraw()

# ---------------------------------------------------------------------------
# 坐标与通用绘制辅助
# ---------------------------------------------------------------------------

func _pos_px(p: Variant) -> Vector2:
	if p is Dictionary:
		var d: Dictionary = p
		return Vector2(float(d.get("x", 0)), float(d.get("y", 0))) / SUB_PER_PX
	return Vector2.ZERO

func _vec_from(v: Variant) -> Vector2:
	if v is Dictionary:
		var d: Dictionary = v
		return Vector2(float(d.get("x", 0)), float(d.get("y", 0)))
	return Vector2.ZERO

func _player_pos_px() -> Vector2:
	var player: Dictionary = view.get("player", {})
	return _pos_px(player.get("pos", {}))

func _clamp_camera(origin: Vector2) -> Vector2:
	var map_px := Vector2(float(map_w) * TILE_PX, float(map_h) * TILE_PX)
	var out := origin
	if map_px.x <= size.x:
		out.x = (map_px.x - size.x) * 0.5
	else:
		out.x = clampf(out.x, 0.0, map_px.x - size.x)
	if map_px.y <= size.y:
		out.y = (map_px.y - size.y) * 0.5
	else:
		out.y = clampf(out.y, 0.0, map_px.y - size.y)
	return out

func _hash(tx: int, ty: int) -> int:
	var h := (tx * 374761393 + ty * 668265263) & 0x7fffffff
	h = ((h ^ (h >> 13)) * 1274126177) & 0x7fffffff
	return h ^ (h >> 16)

func _draw_bar(rect: Rect2, frac: float, fill: Color) -> void:
	draw_rect(rect, Color(0.035, 0.035, 0.035, 0.88))
	var f := clampf(frac, 0.0, 1.0)
	if f > 0.0:
		draw_rect(Rect2(rect.position + Vector2(1.0, 1.0), Vector2((rect.size.x - 2.0) * f, rect.size.y - 2.0)), fill)

func _draw_centered(text: String, cx: float, baseline_y: float, fsize: int, color: Color) -> void:
	if _font == null or text == "":
		return
	var w := 300.0
	var pos := Vector2(cx - w * 0.5, baseline_y)
	draw_string_outline(_font, pos, text, HORIZONTAL_ALIGNMENT_CENTER, w, fsize, 4, Color(0.03, 0.03, 0.03, 0.85 * color.a))
	draw_string(_font, pos, text, HORIZONTAL_ALIGNMENT_CENTER, w, fsize, color)

func _status_text(statuses: Variant) -> String:
	if not (statuses is Array):
		return ""
	var parts := PackedStringArray()
	for s in statuses:
		if s is Dictionary:
			var sd: Dictionary = s
			var lbl := str(sd.get("label", sd.get("kind", "")))
			var rem := int(sd.get("remaining_ticks", 0))
			parts.append("%s %.1fs" % [lbl, float(rem) / 60.0])
	return " ".join(parts)

# ---------------------------------------------------------------------------
# _draw
# ---------------------------------------------------------------------------

func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Color(0.055, 0.060, 0.058))
	if map_w <= 0 or map_h <= 0 or tiles.is_empty():
		return
	_draw_terrain()
	_draw_telegraphs()
	_draw_drops()
	_draw_entities()
	_draw_player()
	_draw_projectiles()
	_draw_effects()
	_draw_floaters()
	_draw_aim_cursor()

func _draw_terrain() -> void:
	var ts := TILE_PX
	var x0 := clampi(int(floor(_camera.x / ts)), 0, map_w - 1)
	var y0 := clampi(int(floor(_camera.y / ts)), 0, map_h - 1)
	var x1 := clampi(int(ceil((_camera.x + size.x) / ts)), 0, map_w - 1)
	var y1 := clampi(int(ceil((_camera.y + size.y) / ts)), 0, map_h - 1)
	for ty in range(y0, y1 + 1):
		var row := ""
		if ty < tiles.size():
			row = str(tiles[ty])
		for tx in range(x0, x1 + 1):
			var ch := "."
			if tx < row.length():
				ch = row.substr(tx, 1)
			var info: Variant = legend.get(ch, {})
			var kind := "grass"
			if info is Dictionary:
				kind = str((info as Dictionary).get("kind", "grass"))
			var base := Vector2(float(tx) * ts, float(ty) * ts) - _camera
			_draw_tile(kind, base, tx, ty)

func _draw_tile(kind: String, base: Vector2, tx: int, ty: int) -> void:
	var rect := Rect2(base, Vector2(TILE_PX, TILE_PX))
	var h := _hash(tx, ty)
	match kind:
		"grass":
			var c := Color(0.300, 0.365, 0.262)
			if (tx + ty) % 2 == 0:
				c = c.lightened(0.035)
			draw_rect(rect, c)
			if h % 3 == 0:
				var ox := float(h % 21) + 4.0
				var oy := float((h / 21) % 21) + 6.0
				var g := Color(0.230, 0.300, 0.200)
				draw_line(base + Vector2(ox, oy), base + Vector2(ox - 2.0, oy - 5.0), g, 1.0)
				draw_line(base + Vector2(ox, oy), base + Vector2(ox + 1.0, oy - 6.0), g, 1.0)
				draw_line(base + Vector2(ox, oy), base + Vector2(ox + 3.0, oy - 4.0), g, 1.0)
		"dark_grass":
			draw_rect(rect, Color(0.185, 0.245, 0.190))
			if h % 4 == 0:
				var ox2 := float(h % 20) + 6.0
				var oy2 := float((h / 20) % 20) + 8.0
				draw_circle(base + Vector2(ox2, oy2), 3.5, Color(0.135, 0.195, 0.155))
				draw_circle(base + Vector2(ox2 + 5.0, oy2 + 2.0), 2.5, Color(0.145, 0.210, 0.165))
		"path":
			draw_rect(rect, Color(0.560, 0.500, 0.385))
			if h % 2 == 0:
				var px := float(h % 24) + 3.0
				var py := float((h / 24) % 24) + 3.0
				draw_circle(base + Vector2(px, py), 1.6, Color(0.475, 0.415, 0.310))
			if h % 7 == 0:
				var px2 := float((h / 7) % 24) + 3.0
				var py2 := float((h / 91) % 24) + 3.0
				draw_circle(base + Vector2(px2, py2), 2.2, Color(0.640, 0.585, 0.465))
		"water":
			draw_rect(rect, Color(0.135, 0.300, 0.340))
			var wave := sin(_time * 1.8 + float(tx) * 0.6 + float(ty) * 1.1)
			var wy := base.y + 11.0 + wave * 2.0
			draw_line(Vector2(base.x + 5.0, wy), Vector2(base.x + 17.0, wy - 1.5), Color(0.360, 0.610, 0.630, 0.55), 1.5)
			draw_line(Vector2(base.x + 17.0, wy + 6.0), Vector2(base.x + 27.0, wy + 4.5), Color(0.360, 0.610, 0.630, 0.40), 1.5)
		"tree":
			draw_rect(rect, Color(0.215, 0.275, 0.205))
			draw_rect(Rect2(base.x + 14.0, base.y + 19.0, 5.0, 11.0), Color(0.230, 0.175, 0.120))
			draw_circle(base + Vector2(16.0, 14.0), 12.5, Color(0.115, 0.205, 0.145))
			draw_circle(base + Vector2(11.0, 12.0), 8.0, Color(0.165, 0.275, 0.185))
			draw_circle(base + Vector2(21.0, 16.0), 7.0, Color(0.145, 0.245, 0.165))
			draw_arc(base + Vector2(16.0, 14.0), 12.5, 0.0, TAU, 20, Color(0.060, 0.110, 0.080, 0.85), 1.5, true)
		"rock":
			draw_rect(rect, Color(0.235, 0.290, 0.220))
			var pts := PackedVector2Array([
				base + Vector2(5.0, 26.0), base + Vector2(8.0, 15.0), base + Vector2(15.0, 8.0),
				base + Vector2(24.0, 11.0), base + Vector2(28.0, 21.0), base + Vector2(25.0, 27.0),
			])
			draw_colored_polygon(pts, Color(0.400, 0.395, 0.365))
			draw_line(base + Vector2(9.0, 15.0), base + Vector2(15.0, 9.0), Color(0.560, 0.550, 0.500), 2.0)
			draw_line(base + Vector2(15.0, 9.0), base + Vector2(23.0, 12.0), Color(0.560, 0.550, 0.500), 2.0)
			draw_polyline(pts, Color(0.110, 0.100, 0.085), 1.5)
		"wall":
			draw_rect(rect, Color(0.150, 0.130, 0.115))
			draw_rect(Rect2(base.x, base.y, TILE_PX, 3.0), Color(0.420, 0.330, 0.220))
			draw_line(base + Vector2(0.0, 16.0), base + Vector2(TILE_PX, 16.0), Color(0.245, 0.215, 0.185), 1.5)
			var off := 8.0 if ((tx + ty) % 2 == 0) else 0.0
			draw_line(base + Vector2(off + 8.0, 3.0), base + Vector2(off + 8.0, 16.0), Color(0.245, 0.215, 0.185), 1.5)
			draw_line(base + Vector2(24.0 - off, 16.0), base + Vector2(24.0 - off, 32.0), Color(0.245, 0.215, 0.185), 1.5)
		"floor":
			draw_rect(rect, Color(0.275, 0.250, 0.220))
			draw_rect(Rect2(base.x + 2.0, base.y + 2.0, TILE_PX - 4.0, TILE_PX - 4.0), Color(0.315, 0.285, 0.250))
			draw_line(base + Vector2(2.0, 16.0), base + Vector2(30.0, 16.0), Color(0.230, 0.205, 0.180), 1.0)
			draw_line(base + Vector2(16.0, 2.0), base + Vector2(16.0, 30.0), Color(0.230, 0.205, 0.180), 1.0)
		"bridge":
			draw_rect(rect, Color(0.430, 0.320, 0.200))
			for i in 5:
				var y := base.y + float(i) * 6.5 + 2.0
				draw_line(Vector2(base.x, y), Vector2(base.x + TILE_PX, y), Color(0.270, 0.190, 0.115), 1.5)
			draw_line(base + Vector2(1.0, 0.0), base + Vector2(1.0, TILE_PX), Color(0.640, 0.470, 0.270), 3.0)
			draw_line(base + Vector2(TILE_PX - 1.0, 0.0), base + Vector2(TILE_PX - 1.0, TILE_PX), Color(0.640, 0.470, 0.270), 3.0)
		_:
			draw_rect(rect, Color(0.240, 0.300, 0.230))

func _draw_telegraphs() -> void:
	var entities: Array = view.get("entities", [])
	var ppos := _player_pos_px()
	for e in entities:
		if not (e is Dictionary):
			continue
		var ent: Dictionary = e
		var tv: Variant = ent.get("telegraph", null)
		if not (tv is Dictionary):
			continue
		var t: Dictionary = tv
		var kind := str(t.get("kind", "circle"))
		var ticks_left := int(t.get("ticks_left", 0))
		var pos_px := _pos_px(t.get("pos", {}))
		var radius_px := maxf(16.0, float(int(t.get("radius", 0))) / SUB_PER_PX)
		var pulse := 0.5 + 0.5 * sin(_time * 9.0)
		if kind == "line":
			var start := pos_px - _camera
			var dir := ppos - pos_px
			if dir.length() < 1.0:
				dir = Vector2(0.0, 1.0)
			dir = dir.normalized()
			var perp := dir.orthogonal()
			var half_w := 18.0
			var tip := start + dir * radius_px
			var pts := PackedVector2Array([
				start + perp * half_w, tip + perp * half_w, tip - perp * half_w, start - perp * half_w,
			])
			draw_colored_polygon(pts, Color(0.800, 0.220, 0.160, 0.18 + 0.12 * pulse))
			draw_polyline(PackedVector2Array([pts[0], pts[1], pts[2], pts[3], pts[0]]), Color(0.950, 0.320, 0.240, 0.88), 2.5)
			draw_colored_polygon(PackedVector2Array([tip + dir * 16.0, tip + perp * 11.0, tip - perp * 11.0]), Color(0.950, 0.320, 0.240, 0.92))
			var label_at := start + dir * minf(radius_px * 0.5, 130.0)
			_draw_centered("冲锋！%.1fs" % (float(ticks_left) / 60.0), label_at.x, label_at.y - 10.0, 16, Color(1.0, 0.58, 0.48))
		else:
			var c := pos_px - _camera
			draw_circle(c, radius_px, Color(0.800, 0.200, 0.150, 0.16 + 0.10 * pulse))
			draw_arc(c, radius_px, 0.0, TAU, 48, Color(0.980, 0.330, 0.250, 0.90), 3.0, true)
			draw_arc(c, radius_px * (0.35 + 0.25 * pulse), 0.0, TAU, 36, Color(0.980, 0.330, 0.250, 0.45), 2.0, true)
			_draw_centered("危险 · %.1fs" % (float(ticks_left) / 60.0), c.x, c.y - 6.0, 16, Color(1.0, 0.64, 0.52))

func _draw_drops() -> void:
	var drops: Array = view.get("drops", [])
	for d in drops:
		if not (d is Dictionary):
			continue
		var drop: Dictionary = d
		var sp := _pos_px(drop.get("pos", {})) - _camera
		if sp.x < -40.0 or sp.y < -40.0 or sp.x > size.x + 40.0 or sp.y > size.y + 40.0:
			continue
		var rc := DhxTheme.rarity_color(str(drop.get("rarity", "common")))
		var bob := sin(_time * 3.0 + float(int(drop.get("id", 0)) % 7)) * 2.0
		var c := sp + Vector2(0.0, bob)
		var diamond := PackedVector2Array([c + Vector2(0.0, -8.0), c + Vector2(7.0, 0.0), c + Vector2(0.0, 8.0), c + Vector2(-7.0, 0.0)])
		draw_colored_polygon(diamond, Color(rc.r, rc.g, rc.b, 0.30))
		draw_polyline(PackedVector2Array([diamond[0], diamond[1], diamond[2], diamond[3], diamond[0]]), rc, 2.0)
		draw_circle(c, 2.6, rc.lightened(0.3))
		var nm := str(drop.get("name", ""))
		var qty := int(drop.get("quantity", 1))
		if qty > 1:
			nm = "%s ×%d" % [nm, qty]
		_draw_centered(nm, sp.x, sp.y - 14.0, 13, rc)

func _draw_entities() -> void:
	var entities: Array = view.get("entities", [])
	var interact: Variant = view.get("interact", null)
	var interact_target := ""
	if interact is Dictionary:
		interact_target = str((interact as Dictionary).get("target", ""))
	for e in entities:
		if not (e is Dictionary):
			continue
		var ent: Dictionary = e
		if bool(ent.get("hidden", false)):
			continue
		var kind := str(ent.get("kind", ""))
		var sp := _pos_px(ent.get("pos", {})) - _camera
		if sp.x < -140.0 or sp.y < -140.0 or sp.x > size.x + 140.0 or sp.y > size.y + 140.0:
			continue
		match kind:
			"enemy":
				_draw_enemy(ent, sp)
			"npc":
				_draw_npc(ent, sp, interact_target != "" and interact_target == str(ent.get("def_id", "")))
			"interactable":
				_draw_interactable(ent, sp, interact_target != "" and interact_target == str(ent.get("def_id", "")))

func _draw_enemy(ent: Dictionary, sp: Vector2) -> void:
	var def_id := str(ent.get("def_id", ""))
	var boss := bool(ent.get("is_boss", false))
	var hp := int(ent.get("hp", 0))
	var max_hp := maxi(1, int(ent.get("max_hp", 1)))
	var eid := int(ent.get("id", 0))
	var flash := float(_entity_flash.get(eid, 0.0))
	var body_r := maxf(11.0, float(int(ent.get("radius", 300))) / SUB_PER_PX)
	# 阴影
	draw_circle(sp + Vector2(0.0, body_r * 0.75), body_r * 0.95, Color(0.0, 0.0, 0.0, 0.32))
	if boss:
		var pulse := 0.5 + 0.5 * sin(_time * 4.0)
		draw_circle(sp, 46.0 + pulse * 4.0, Color(0.800, 0.200, 0.150, 0.12 + 0.06 * pulse))
		draw_arc(sp, 42.0, 0.0, TAU, 36, Color(0.900, 0.300, 0.220, 0.45), 2.0, true)
	# 元素光环
	var el := str(ent.get("element", ""))
	if el != "":
		draw_arc(sp + Vector2(0.0, 8.0), body_r + 3.0, 0.0, TAU, 24, Color(DhxTheme.element_color(el), 0.30), 1.5, true)
	var body_h := 0.0
	var scale_h := _draw_enemy_sprite(def_id, sp, flash)
	if scale_h > 0.0:
		body_h = scale_h
	else:
		body_h = _draw_enemy_shape(def_id, sp, body_r)
	# 名字与血条
	var bar_w := 76.0 if boss else 40.0
	var bar_y := sp.y - body_h - 14.0
	_draw_centered(str(ent.get("name", "")), sp.x, bar_y - 4.0, 14, Color(1.0, 0.86, 0.80) if boss else DhxTheme.PAPER)
	_draw_bar(Rect2(sp.x - bar_w * 0.5, bar_y, bar_w, 6.0 if boss else 5.0), float(hp) / float(max_hp), Color(0.820, 0.250, 0.200))
	# 状态与蓄力提示
	var status_line := _status_text(ent.get("statuses", []))
	if str(ent.get("state", "")) == "windup":
		status_line = ("蓄力！ " + status_line).strip_edges()
	if status_line != "":
		_draw_centered(status_line, sp.x, bar_y + 18.0, 12, DhxTheme.GOLD)

func _draw_enemy_sprite(def_id: String, sp: Vector2, flash: float) -> float:
	var tex: Texture2D = null
	var fw := 52
	var fh := 34
	var target_h := 52.0
	var mod := Color(1.0, 1.0, 1.0, 1.0)
	match def_id:
		"enemy.wolf":
			tex = _tex_wolf
		"enemy.vine":
			tex = _tex_vine
			fw = 44
			fh = 42
			target_h = 50.0
		"enemy.shade":
			tex = _tex_shade
			fw = 44
			fh = 30
			target_h = 46.0
			mod = Color(0.78, 0.88, 1.0, 0.92)
		"enemy.boss.wolf_king":
			tex = _tex_boss
			target_h = 92.0
			mod = Color(0.82, 0.64, 0.58, 1.0)
		_:
			return 0.0
	if tex == null:
		return 0.0
	var frames := maxi(1, int(tex.get_width() / fw))
	var frame := int(_time * 9.0) % frames
	var dst_w := target_h * float(fw) / float(fh)
	var top := target_h * 0.72
	var dst := Rect2(sp.x - dst_w * 0.5, sp.y - top, dst_w, target_h)
	var src := Rect2(float(frame * fw), 0.0, float(fw), float(fh))
	if flash > 0.0:
		mod = Color(1.0, 0.62, 0.55, 1.0)
	draw_texture_rect_region(tex, dst, src, mod)
	return top

func _draw_enemy_shape(def_id: String, sp: Vector2, body_r: float) -> float:
	match def_id:
		"enemy.vine":
			draw_line(sp + Vector2(-6.0, 14.0), sp + Vector2(-10.0, -8.0), Color(0.20, 0.42, 0.22), 4.0)
			draw_line(sp + Vector2(0.0, 14.0), sp + Vector2(0.0, -14.0), Color(0.24, 0.48, 0.25), 4.0)
			draw_line(sp + Vector2(6.0, 14.0), sp + Vector2(11.0, -6.0), Color(0.20, 0.42, 0.22), 4.0)
			draw_circle(sp + Vector2(-10.0, -10.0), 6.0, Color(0.45, 0.70, 0.32))
			draw_circle(sp + Vector2(0.0, -16.0), 7.0, Color(0.55, 0.78, 0.36))
			draw_circle(sp + Vector2(11.0, -8.0), 6.0, Color(0.45, 0.70, 0.32))
			draw_circle(sp + Vector2(0.0, -16.0), 2.0, Color(0.90, 0.30, 0.20))
			return 28.0
		"enemy.shade":
			draw_circle(sp + Vector2(0.0, 2.0), body_r, Color(0.10, 0.10, 0.18, 0.85))
			draw_circle(sp + Vector2(-5.0, -2.0), 2.5, Color(0.75, 0.90, 1.0))
			draw_circle(sp + Vector2(5.0, -2.0), 2.5, Color(0.75, 0.90, 1.0))
			return body_r + 8.0
		"enemy.boss.wolf_king":
			var pts := PackedVector2Array([
				sp + Vector2(-22.0, 12.0), sp + Vector2(-18.0, -8.0), sp + Vector2(-8.0, -22.0),
				sp + Vector2(10.0, -20.0), sp + Vector2(22.0, -4.0), sp + Vector2(20.0, 12.0),
			])
			draw_colored_polygon(pts, Color(0.240, 0.220, 0.230))
			draw_colored_polygon(PackedVector2Array([sp + Vector2(-14.0, -14.0), sp + Vector2(-10.0, -30.0), sp + Vector2(-4.0, -18.0)]), Color(0.240, 0.220, 0.230))
			draw_colored_polygon(PackedVector2Array([sp + Vector2(6.0, -18.0), sp + Vector2(12.0, -32.0), sp + Vector2(16.0, -16.0)]), Color(0.240, 0.220, 0.230))
			draw_circle(sp + Vector2(8.0, -8.0), 3.0, Color(0.980, 0.300, 0.220))
			draw_circle(sp + Vector2(-2.0, -8.0), 2.2, Color(0.980, 0.300, 0.220))
			return body_r + 20.0
		_:
			var pts2 := PackedVector2Array([
				sp + Vector2(-15.0, 10.0), sp + Vector2(-11.0, -4.0), sp + Vector2(0.0, -13.0),
				sp + Vector2(13.0, -6.0), sp + Vector2(15.0, 10.0),
			])
			draw_colored_polygon(pts2, Color(0.330, 0.310, 0.300))
			draw_colored_polygon(PackedVector2Array([sp + Vector2(-8.0, -8.0), sp + Vector2(-6.0, -19.0), sp + Vector2(-1.0, -11.0)]), Color(0.330, 0.310, 0.300))
			draw_colored_polygon(PackedVector2Array([sp + Vector2(4.0, -10.0), sp + Vector2(8.0, -20.0), sp + Vector2(10.0, -8.0)]), Color(0.330, 0.310, 0.300))
			draw_circle(sp + Vector2(6.0, -4.0), 2.0, Color(0.950, 0.320, 0.240))
			return 24.0

func _draw_npc(ent: Dictionary, sp: Vector2, highlighted: bool) -> void:
	if highlighted:
		var pulse := 0.5 + 0.5 * sin(_time * 5.0)
		draw_arc(sp, 21.0 + pulse * 2.0, 0.0, TAU, 28, Color(0.565, 0.839, 0.706, 0.90), 2.5, true)
	draw_circle(sp + Vector2(0.0, 13.0), 10.0, Color(0.0, 0.0, 0.0, 0.32))
	var def_id := str(ent.get("def_id", ""))
	var palette := [Color(0.360, 0.300, 0.420), Color(0.420, 0.340, 0.220), Color(0.220, 0.360, 0.340), Color(0.380, 0.240, 0.240), Color(0.300, 0.360, 0.300)]
	var idx := absi(_hash(def_id.length(), def_id.unicode_at(0) if def_id.length() > 0 else 0)) % palette.size()
	var robe: Color = palette[idx]
	var body := PackedVector2Array([sp + Vector2(0.0, -7.0), sp + Vector2(10.0, 15.0), sp + Vector2(-10.0, 15.0)])
	draw_colored_polygon(body, robe)
	draw_line(sp + Vector2(-5.0, 5.0), sp + Vector2(5.0, 5.0), Color(0.725, 0.541, 0.290), 2.0)
	draw_circle(sp + Vector2(0.0, -14.0), 5.8, Color(0.880, 0.780, 0.650))
	draw_circle(sp + Vector2(0.0, -19.5), 3.2, Color(0.140, 0.120, 0.110))
	_draw_centered(str(ent.get("name", ent.get("label", ""))), sp.x, sp.y + 32.0, 13, DhxTheme.PAPER)

func _draw_interactable(ent: Dictionary, sp: Vector2, highlighted: bool) -> void:
	var ikind := str(ent.get("interact_kind", ""))
	var pulse := 0.5 + 0.5 * sin(_time * 4.0)
	if highlighted:
		draw_arc(sp, 27.0 + pulse * 3.0, 0.0, TAU, 30, Color(0.565, 0.839, 0.706, 0.95), 2.5, true)
		draw_circle(sp, 27.0, Color(0.565, 0.839, 0.706, 0.08 + 0.06 * pulse))
	if ikind == "bounty_board":
		draw_circle(sp + Vector2(0.0, 17.0), 20.0, Color(0.0, 0.0, 0.0, 0.30))
		draw_rect(Rect2(sp.x - 15.0, sp.y - 2.0, 5.0, 19.0), Color(0.280, 0.190, 0.110))
		draw_rect(Rect2(sp.x + 10.0, sp.y - 2.0, 5.0, 19.0), Color(0.280, 0.190, 0.110))
		draw_rect(Rect2(sp.x - 20.0, sp.y - 20.0, 40.0, 26.0), Color(0.360, 0.255, 0.155))
		draw_rect(Rect2(sp.x - 20.0, sp.y - 20.0, 40.0, 26.0), DhxTheme.BRONZE, false, 2.0)
		draw_rect(Rect2(sp.x - 15.0, sp.y - 16.0, 11.0, 14.0), Color(0.905, 0.855, 0.730))
		draw_rect(Rect2(sp.x - 1.0, sp.y - 17.0, 12.0, 15.0), Color(0.850, 0.800, 0.680))
		draw_line(sp + Vector2(-12.0, -11.0), sp + Vector2(-7.0, -11.0), Color(0.200, 0.160, 0.120), 1.0)
		draw_line(sp + Vector2(-12.0, -7.0), sp + Vector2(-7.0, -7.0), Color(0.200, 0.160, 0.120), 1.0)
		draw_line(sp + Vector2(2.0, -11.0), sp + Vector2(8.0, -11.0), Color(0.200, 0.160, 0.120), 1.0)
		_draw_centered(str(ent.get("name", "悬赏板")), sp.x, sp.y - 26.0, 14, DhxTheme.GOLD)
	elif ikind == "portal":
		var r := 18.0 + pulse * 3.0
		draw_circle(sp, r, Color(0.157, 0.322, 0.263, 0.55))
		draw_arc(sp, r, 0.0, TAU, 32, Color(0.565, 0.839, 0.706, 0.90), 2.5, true)
		draw_arc(sp, r * 0.62, _time * 1.5, _time * 1.5 + PI * 1.4, 24, Color(0.914, 0.757, 0.412, 0.85), 2.0, true)
		draw_circle(sp, 4.0, Color(0.85, 0.98, 0.90, 0.85))
		_draw_centered(str(ent.get("name", "传送点")), sp.x, sp.y - 28.0, 14, DhxTheme.JADE_BRIGHT)
	else:
		draw_rect(Rect2(sp.x - 10.0, sp.y - 10.0, 20.0, 20.0), Color(0.360, 0.300, 0.220))
		draw_rect(Rect2(sp.x - 10.0, sp.y - 10.0, 20.0, 20.0), DhxTheme.BRONZE, false, 2.0)
		_draw_centered(str(ent.get("name", ent.get("label", ""))), sp.x, sp.y - 18.0, 13, DhxTheme.PAPER)

func _draw_player() -> void:
	var player: Dictionary = view.get("player", {})
	if player.is_empty():
		return
	var sp := _pos_px(player.get("pos", {})) - _camera
	var aim := _vec_from(player.get("aim", {}))
	if aim.length() < 0.01:
		aim = _vec_from(player.get("facing", {}))
	if aim.length() < 0.01:
		aim = Vector2(0.0, -1.0)
	aim = aim.normalized()
	var dead := bool(player.get("dead", false))
	var shield := int(player.get("shield", 0))
	var meditating := bool(player.get("meditating", false))
	var defending := bool(player.get("defending", false))
	# 阴影
	draw_circle(sp + Vector2(0.0, 13.0), 11.0, Color(0.0, 0.0, 0.0, 0.35))
	# 打坐灵光
	if meditating and not dead:
		var pulse := 0.5 + 0.5 * sin(_time * 3.0)
		draw_circle(sp, 24.0 + pulse * 5.0, Color(0.373, 0.659, 0.541, 0.10 + 0.08 * pulse))
		draw_arc(sp, 22.0 + pulse * 4.0, 0.0, TAU, 32, Color(0.565, 0.839, 0.706, 0.55), 2.0, true)
	# 护盾
	if shield > 0 and not dead:
		draw_arc(sp, 25.0, 0.0, TAU, 36, Color(0.480, 0.760, 0.980, 0.82), 2.5, true)
		draw_arc(sp, 28.0, 0.0, TAU, 36, Color(0.480, 0.760, 0.980, 0.25), 5.0, true)
	if dead:
		draw_rect(Rect2(sp.x - 8.0, sp.y - 4.0, 16.0, 18.0), Color(0.420, 0.420, 0.420))
		_draw_centered("已身死", sp.x, sp.y - 16.0, 13, DhxTheme.CINNABAR)
	else:
		var robe := Color(0.235, 0.470, 0.380)
		if defending:
			robe = Color(0.300, 0.520, 0.560)
		var body := PackedVector2Array([sp + Vector2(0.0, -7.0), sp + Vector2(10.0, 15.0), sp + Vector2(-10.0, 15.0)])
		draw_colored_polygon(body, robe)
		draw_line(sp + Vector2(-10.0, 15.0), sp + Vector2(10.0, 15.0), Color(0.130, 0.270, 0.220), 2.0)
		draw_line(sp + Vector2(-6.0, 5.0), sp + Vector2(6.0, 5.0), Color(0.725, 0.541, 0.290), 2.5)
		draw_circle(sp + Vector2(0.0, -14.0), 6.2, Color(0.900, 0.800, 0.670))
		draw_circle(sp + Vector2(0.0, -20.0), 3.4, Color(0.105, 0.090, 0.080))
		draw_line(sp + Vector2(-6.0, -17.0), sp + Vector2(6.0, -17.0), Color(0.105, 0.090, 0.080), 2.0)
		var hand := sp + aim * 8.0 + Vector2(0.0, 2.0)
		var tip := sp + aim * 27.0 + Vector2(0.0, 2.0)
		draw_line(hand, tip, Color(0.900, 0.920, 0.880), 2.6)
		draw_line(hand, hand + aim * 4.0 - aim.orthogonal() * 4.0, Color(0.725, 0.541, 0.290), 2.0)
		draw_circle(sp + aim * 34.0, 2.4, Color(0.565, 0.839, 0.706, 0.85))
		if defending:
			var ang := aim.angle()
			draw_arc(sp, 22.0, ang - 0.9, ang + 0.9, 18, Color(0.914, 0.757, 0.412), 5.0, true)
			draw_arc(sp, 22.0, ang - 0.9, ang + 0.9, 18, Color(1.0, 0.95, 0.80), 2.0, true)
	# 气血/灵力小条
	var max_hp := maxi(1, int(player.get("max_hp", 1)))
	var hp := clampi(int(player.get("hp", 0)), 0, max_hp)
	var max_mp := maxi(1, int(player.get("max_mp", 1)))
	var mp := clampi(int(player.get("mp", 0)), 0, max_mp)
	var bx := sp.x - 20.0
	var by := sp.y - 38.0
	_draw_bar(Rect2(bx, by, 40.0, 5.0), float(hp) / float(max_hp), DhxTheme.CINNABAR)
	_draw_bar(Rect2(bx, by + 6.0, 40.0, 3.0), float(mp) / float(max_mp), Color(0.360, 0.640, 0.880))
	var nm := str(player.get("name", ""))
	if nm != "":
		_draw_centered(nm, sp.x, by - 4.0, 13, DhxTheme.PAPER)
	var casting: Variant = player.get("casting", null)
	if casting is Dictionary and not dead:
		var cd: Dictionary = casting
		var cname := str(cd.get("name", ""))
		var rem := int(cd.get("remaining_ticks", 0))
		if cname != "":
			_draw_centered("%s %.1fs" % [cname, float(rem) / 60.0], sp.x, sp.y + 36.0, 13, DhxTheme.JADE_BRIGHT)

func _draw_projectiles() -> void:
	var projectiles: Array = view.get("projectiles", [])
	var ppos := _player_pos_px()
	for p in projectiles:
		if not (p is Dictionary):
			continue
		var pr: Dictionary = p
		var sp := _pos_px(pr.get("pos", {})) - _camera
		var r := maxf(4.0, float(int(pr.get("radius", 200))) / SUB_PER_PX)
		var color := DhxTheme.element_color(str(pr.get("element", "")))
		if str(pr.get("element", "")) == "":
			color = DhxTheme.JADE_BRIGHT
		var dir := sp - (ppos - _camera)
		if dir.length() > 1.0:
			dir = dir.normalized()
			draw_line(sp - dir * 16.0, sp, Color(color.r, color.g, color.b, 0.40), r)
		draw_circle(sp, r + 5.0, Color(color.r, color.g, color.b, 0.18))
		draw_circle(sp, r, color)
		draw_circle(sp, r * 0.45, Color(1.0, 1.0, 1.0, 0.85))

func _draw_effects() -> void:
	for e in _effects:
		if not (e is Dictionary):
			continue
		var ef: Dictionary = e
		var kind := str(ef.get("kind", ""))
		var c := (ef.get("pos", Vector2.ZERO) as Vector2) - _camera
		var radius := float(ef.get("radius", 24.0))
		var ttl := float(ef.get("ttl", 0.0))
		var max_ttl := maxf(0.001, float(ef.get("max_ttl", 0.3)))
		var t := clampf(1.0 - ttl / max_ttl, 0.0, 1.0)
		if kind == "ping":
			draw_arc(c, radius * (0.85 + 0.3 * t), 0.0, TAU, 40, Color(1.0, 0.42, 0.30, 0.80 * (1.0 - t)), 3.0, true)
		elif kind == "explosion":
			var r := radius * (0.35 + 0.90 * t)
			var a := 1.0 - t
			draw_circle(c, r, Color(1.0, 0.45, 0.15, 0.35 * a))
			draw_circle(c, r * 0.60, Color(1.0, 0.75, 0.30, 0.42 * a))
			draw_arc(c, r, 0.0, TAU, 44, Color(1.0, 0.60, 0.20, 0.90 * a), 3.0, true)
			if t < 0.55:
				_draw_centered("爆炸", c.x, c.y - 6.0, 18, Color(1.0, 0.85, 0.60, a))

func _draw_floaters() -> void:
	for f in _floaters:
		if not (f is Dictionary):
			continue
		var fl: Dictionary = f
		var sp := (fl.get("pos", Vector2.ZERO) as Vector2) - _camera
		var ttl := float(fl.get("ttl", 0.0))
		var max_ttl := maxf(0.001, float(fl.get("max_ttl", 1.0)))
		var alpha := clampf(ttl / minf(0.5, max_ttl), 0.0, 1.0)
		var color: Color = fl.get("color", DhxTheme.PAPER)
		var fsize := 22 if bool(fl.get("big", false)) else 16
		_draw_centered(str(fl.get("text", "")), sp.x, sp.y, fsize, Color(color.r, color.g, color.b, alpha))

func _draw_aim_cursor() -> void:
	if not _has_mouse:
		return
	var c := _mouse_world - _camera
	var col := Color(0.565, 0.839, 0.706, 0.80)
	draw_arc(c, 9.0, 0.0, TAU, 24, col, 1.5, true)
	draw_line(c + Vector2(-14.0, 0.0), c + Vector2(-5.0, 0.0), col, 1.5)
	draw_line(c + Vector2(5.0, 0.0), c + Vector2(14.0, 0.0), col, 1.5)
	draw_line(c + Vector2(0.0, -14.0), c + Vector2(0.0, -5.0), col, 1.5)
	draw_line(c + Vector2(0.0, 5.0), c + Vector2(0.0, 14.0), col, 1.5)

extends Control
## 世界渲染：地形（tiles+legend）、实体、玩家、投射物、掉落、预警与飘字。
## 全部以 _draw 自绘；怪物贴图缺失时自动回退为形状绘制。

const DhxTheme = preload("res://scripts/theme.gd")

const SCENERY = preload("res://assets/dahuang/village.png")
const PEOPLE = preload("res://assets/dahuang/residents.png")
const MEADOW = preload("res://assets/dahuang/meadow.png")
const REGIONS := [
 Rect2(8,29,428,356), Rect2(438,45,384,324), Rect2(838,26,409,340),
 Rect2(7,437,412,364), Rect2(420,412,408,395), Rect2(828,429,421,373),
 Rect2(0,840,424,390), Rect2(426,842,404,386), Rect2(847,837,395,396)]
const PEOPLE_IDS := {"npc.village_head":1,"npc.cen_po":2,"npc.blacksmith":3,"npc.herbalist":4,"npc.peddler":5,"npc.child":6,"npc.woodcutter":7,"npc.innkeeper":8}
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
var _tex_slime: Texture2D
var _tex_turtle: Texture2D
var _tex_bee: Texture2D
var _tex_mushroom: Texture2D
var _tex_bat: Texture2D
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
	_tex_slime = _try_load(SPRITE_DIR + "Slime/Idle-Run (44x30).png")
	_tex_turtle = _try_load(SPRITE_DIR + "Turtle/Idle 1 (44x26).png")
	_tex_bee = _try_load(SPRITE_DIR + "Bee/Idle (36x34).png")
	_tex_mushroom = _try_load(SPRITE_DIR + "Mushroom/Idle (32x32).png")
	_tex_bat = _try_load(SPRITE_DIR + "Bat/Idle (46x30).png")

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

func add_explosion(world_px: Vector2, radius_px: float, ttl: float = 0.55, color: Color = Color(1.0, 0.45, 0.15)) -> void:
	_effects.append({
		"kind": "explosion",
		"pos": world_px,
		"radius": maxf(radius_px, 28.0),
		"color": color,
		"ttl": ttl,
		"max_ttl": ttl,
	})

## 庚金剑气：一条由施法者射向终点的元素剑虹（世界像素坐标）。
func add_beam(from_world_px: Vector2, to_world_px: Vector2, width_px: float, color: Color) -> void:
	_effects.append({
		"kind": "beam",
		"from": from_world_px,
		"to": to_world_px,
		"width": maxf(width_px, 8.0),
		"color": color,
		"ttl": 0.32,
		"max_ttl": 0.32,
	})

## 五行连携命中时的扩散灵环与题字（相生为青金，相克为朱金）。
func add_reaction(world_px: Vector2, radius_px: float, color: Color, label: String) -> void:
	_effects.append({
		"kind": "reaction",
		"pos": world_px,
		"radius": maxf(radius_px, 30.0),
		"color": color,
		"label": label,
		"ttl": 0.70,
		"max_ttl": 0.70,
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
	var area := str(map_data.get("id", ""))
	var tint := Color("bed3c6") if area == "map.shidengdu" else Color("96cbcb") if area == "map.wuting" else Color("75978a")
	for y in range(y0 / 16, y1 / 16 + 1):
		for x in range(x0 / 16, x1 / 16 + 1):
			draw_texture_rect(MEADOW, Rect2(Vector2(x,y) * 512 - _camera, Vector2(513,513)), false, tint)
	var trees: Array[Vector2] = []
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
			if kind == "tree":
				trees.append(Vector2(tx+0.5,ty+1.1))
			elif area in ["map.shidengdu","map.wuting","map.jianhe","map.tiangong","map.bailu","map.wanshou"] and kind in ["wall","window","roof"]:
				continue
			else:
				_draw_tile(kind, base, tx, ty)
	for tree in trees:
		var n := _hash(int(tree.x),int(tree.y))
		_prop(8 if n % 5 == 0 else 6,tree.x,tree.y,56+n%19,62+n%17,Color("95bfa6"))
	if area == "map.shidengdu":
		_prop(0,17.5,13,310,239)
		_prop(1,31,12,272,213)
		_prop(2,48.5,15,310,240)
		_prop(3,17.5,41,310,240)
		_prop(4,50.5,42,310,270)
		_prop(5,36.5,18.1,211,155)
		_prop(6,32.5,22.2,170,151)
		_prop(7,44.7,24.3,170,163)
		_prop(8,27,28.8,134,112)
		_prop(7,31,32,155,143)
		_prop(6,45.6,32.5,170,160)
		_prop(8,40,19,111,92)
		_prop(7,24,15,161,148)
	elif area == "map.wuting":
		_prop(0,5.5,12.2,187,143)
		_prop(3,51.5,12.2,187,143)
		_prop(7,13,9,153,142)
		_prop(6,25,8,155,139)
		_prop(8,10,18,135,112)
		_prop(7,51,19,149,132)
		_prop(8,23,26,135,112)
		_prop(6,13,26,165,152)
		_prop(5,28.5,26,153,121)
		_spirit_pool(Vector2(28.5,12.5)*TILE_PX-_camera)
	elif area in ["map.jianhe","map.tiangong","map.bailu","map.wanshou"]:
		var theme := area.replace("map.","")
		_prop(0,22.5,6,222,159)
		_prop(2,5.5,6,145,124)
		_prop(1,38.5,6,145,124)
		for x in [6,38]:
			_prop(6 if theme == "jianhe" else 7,x,15,138,138)
			_prop(8 if theme == "jianhe" else 7,x,19,132,137)
		_prop(5,22.5,22,152,130)
	elif area == "map.heifenglin":
		_spirit_pool(Vector2(50.5,30.5)*TILE_PX-_camera)

func _spirit_pool(center: Vector2) -> void:
	draw_circle(center,55,Color("294f52bf"))
	for r in [36,50,55]:
		draw_arc(center,r,0,TAU,64,Color("b7e7d6"),1.5,true)
	for i in 12:
		var v := Vector2.RIGHT.rotated(i*TAU/12 + _time*0.08)
		draw_line(center+v*40,center+v*47,DhxTheme.GOLD,2)
		draw_circle(center+v*30,2,Color("edfffa"))

func _prop(index: int, x: float, y: float, w: float, h: float, tint: Color = Color.WHITE) -> void:
	var foot := Vector2(x,y)*TILE_PX - _camera
	draw_texture_rect_region(SCENERY,Rect2(foot.x-w/2,foot.y-h,w,h),REGIONS[index],tint)

func _person(index: int, sp: Vector2, extent: float, tint: Color = Color.WHITE) -> void:
	draw_texture_rect_region(PEOPLE,Rect2(sp.x-extent/2,sp.y+16-extent,extent,extent),Rect2((index%3)*418,(index/3)*418,418,418),tint)

func _draw_tile(kind: String, base: Vector2, tx: int, ty: int) -> void:
	var rect := Rect2(base, Vector2(TILE_PX, TILE_PX))
	var h := _hash(tx, ty)
	match kind:
		"grass":
			pass
		"dark_grass":
			draw_rect(rect, Color(0.05,0.19,0.21,0.28))
		"path":
			draw_rect(rect, Color(0.65, 0.54, 0.39,0.81))
			for j in 5:
				var offset := Vector2((h+j*13)%31,(h/71+j*7)%31)
				draw_line(base+offset,base+offset+Vector2(3,1),Color("6f533944"),1.4)
			if h % 2 == 0:
				var px := float(h % 24) + 3.0
				var py := float((h / 24) % 24) + 3.0
				draw_circle(base + Vector2(px, py), 1.6, Color(0.475, 0.415, 0.310))
			if h % 7 == 0:
				var px2 := float((h / 7) % 24) + 3.0
				var py2 := float((h / 91) % 24) + 3.0
				draw_circle(base + Vector2(px2, py2), 2.2, Color(0.640, 0.585, 0.465))
		"water":
			draw_rect(rect, Color("25555c"))
			var wave := sin(_time * 1.8 + float(tx) * 0.6 + float(ty) * 1.1)
			var ripple := base + Vector2(3 + h%14, 5 + (h/17)%22 + wave*2)
			draw_line(ripple, ripple+Vector2(7 + h%9,-1.5),Color("9fd4c486"),1.3)
			if h%3 == 0:
				draw_line(ripple+Vector2(4,4),ripple+Vector2(15,3),Color("74c2bd62"),1.4)
			for side in [-1,1]:
				if ty+side < 0 or ty+side >= map_h or str(tiles[ty+side])[tx] in ["~","="]:
					continue
				var shore := base+Vector2(0,16+side*16)
				draw_line(shore,shore+Vector2(32,0),Color("86b8a66b"),8)
				for j in 4:
					var edge := shore + Vector2(4+j*8, -side*((h>>(j*3))%6))
					draw_circle(edge,4.5,Color("598e82"))
					draw_arc(edge,5,0 if side<0 else PI,PI if side<0 else TAU,8,Color("b6dfc9a0"),1.0)
		"rock":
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
		"flower":
			var fc := [Color(0.930, 0.780, 0.420), Color(0.860, 0.520, 0.560), Color(0.820, 0.860, 0.930)]
			var ci: int = h % fc.size()
			var fx := base.x + float(h % 16) + 8.0
			var fy := base.y + float((h / 16) % 16) + 8.0
			draw_circle(Vector2(fx, fy), 3.2, fc[ci])
			draw_circle(Vector2(fx + 7.0, fy + 5.0), 2.4, fc[(ci + 1) % fc.size()])
			draw_circle(Vector2(fx - 5.0, fy + 8.0), 2.0, fc[(ci + 2) % fc.size()])
		"stone_floor":
			draw_rect(rect, Color(0.430, 0.420, 0.390))
			draw_rect(Rect2(base.x + 1.0, base.y + 1.0, TILE_PX - 2.0, TILE_PX - 2.0), Color(0.480, 0.465, 0.430))
			draw_line(base + Vector2(0.0, 16.0), base + Vector2(TILE_PX, 16.0), Color(0.360, 0.350, 0.320), 1.5)
			draw_line(base + Vector2(16.0, 0.0), base + Vector2(16.0, 16.0), Color(0.360, 0.350, 0.320), 1.5)
			draw_line(base + Vector2(8.0, 16.0), base + Vector2(8.0, TILE_PX), Color(0.360, 0.350, 0.320), 1.5)
			draw_line(base + Vector2(24.0, 16.0), base + Vector2(24.0, TILE_PX), Color(0.360, 0.350, 0.320), 1.5)
		"wood_floor":
			draw_rect(rect, Color(0.420, 0.300, 0.190))
			for i in 4:
				var wy2 := base.y + float(i) * 8.0 + 1.0
				draw_line(Vector2(base.x, wy2), Vector2(base.x + TILE_PX, wy2), Color(0.320, 0.220, 0.135), 1.2)
			draw_line(base + Vector2(0.0, 8.0), base + Vector2(0.0, 16.0), Color(0.320, 0.220, 0.135), 1.2)
			draw_line(base + Vector2(TILE_PX, 24.0), base + Vector2(TILE_PX, 32.0), Color(0.320, 0.220, 0.135), 1.2)
		"rug":
			draw_rect(rect, Color(0.420, 0.190, 0.180))
			draw_rect(Rect2(base.x + 2.0, base.y + 2.0, TILE_PX - 4.0, TILE_PX - 4.0), Color(0.520, 0.250, 0.220))
			draw_rect(Rect2(base.x + 6.0, base.y + 6.0, TILE_PX - 12.0, TILE_PX - 12.0), Color(0.640, 0.470, 0.230), false, 1.5)
			draw_circle(base + Vector2(16.0, 16.0), 3.0, Color(0.720, 0.560, 0.300))
		"roof":
			draw_rect(rect, Color(0.240, 0.250, 0.290))
			for i in 4:
				var ry := base.y + float(i) * 8.0
				draw_line(Vector2(base.x, ry), Vector2(base.x + TILE_PX, ry), Color(0.150, 0.160, 0.200), 1.5)
				var off := 8.0 if (i % 2 == 0) else 0.0
				draw_line(Vector2(base.x + off, ry), Vector2(base.x + off, ry + 8.0), Color(0.150, 0.160, 0.200), 1.2)
				draw_line(Vector2(base.x + off + 16.0, ry), Vector2(base.x + off + 16.0, ry + 8.0), Color(0.150, 0.160, 0.200), 1.2)
			draw_line(base + Vector2(0.0, 0.0), base + Vector2(TILE_PX, 0.0), Color(0.420, 0.380, 0.340), 2.0)
		"fence":
			draw_rect(rect, Color(0.300, 0.365, 0.262))
			draw_line(base + Vector2(2.0, 12.0), base + Vector2(30.0, 12.0), Color(0.480, 0.340, 0.200), 3.0)
			draw_line(base + Vector2(2.0, 22.0), base + Vector2(30.0, 22.0), Color(0.480, 0.340, 0.200), 3.0)
			for px2 in [6.0, 16.0, 26.0]:
				draw_rect(Rect2(base.x + px2 - 2.0, base.y + 6.0, 4.0, 22.0), Color(0.380, 0.260, 0.150))
		"well":
			draw_rect(rect, Color(0.430, 0.420, 0.390))
			draw_circle(base + Vector2(16.0, 18.0), 13.0, Color(0.360, 0.350, 0.330))
			draw_circle(base + Vector2(16.0, 18.0), 9.0, Color(0.110, 0.220, 0.260))
			draw_arc(base + Vector2(16.0, 18.0), 13.0, 0.0, TAU, 24, Color(0.560, 0.540, 0.500), 2.0, true)
			draw_line(base + Vector2(4.0, 6.0), base + Vector2(28.0, 6.0), Color(0.400, 0.280, 0.160), 3.0)
			draw_line(base + Vector2(6.0, 6.0), base + Vector2(6.0, 18.0), Color(0.400, 0.280, 0.160), 2.5)
			draw_line(base + Vector2(26.0, 6.0), base + Vector2(26.0, 18.0), Color(0.400, 0.280, 0.160), 2.5)
		"bed":
			draw_rect(rect, Color(0.420, 0.300, 0.190))
			draw_rect(Rect2(base.x + 3.0, base.y + 5.0, TILE_PX - 6.0, TILE_PX - 8.0), Color(0.760, 0.720, 0.640))
			draw_rect(Rect2(base.x + 4.0, base.y + 6.0, TILE_PX - 8.0, 9.0), Color(0.900, 0.880, 0.820))
			draw_rect(Rect2(base.x + 3.0, base.y + 15.0, TILE_PX - 6.0, TILE_PX - 18.0), Color(0.460, 0.260, 0.280))
			draw_line(base + Vector2(3.0, 24.0), base + Vector2(29.0, 24.0), Color(0.600, 0.420, 0.240), 1.5)
		"table":
			draw_rect(rect, Color(0.420, 0.300, 0.190))
			draw_rect(Rect2(base.x + 3.0, base.y + 6.0, TILE_PX - 6.0, 18.0), Color(0.520, 0.360, 0.210))
			draw_rect(Rect2(base.x + 3.0, base.y + 6.0, TILE_PX - 6.0, 18.0), Color(0.300, 0.200, 0.120), false, 1.5)
			draw_circle(base + Vector2(16.0, 15.0), 4.0, Color(0.840, 0.800, 0.720))
		"chair":
			draw_rect(rect, Color(0.420, 0.300, 0.190))
			draw_rect(Rect2(base.x + 8.0, base.y + 6.0, 16.0, 8.0), Color(0.460, 0.320, 0.190))
			draw_rect(Rect2(base.x + 8.0, base.y + 14.0, 16.0, 10.0), Color(0.560, 0.400, 0.240))
			draw_rect(Rect2(base.x + 8.0, base.y + 14.0, 16.0, 10.0), Color(0.300, 0.200, 0.120), false, 1.5)
		"cabinet":
			draw_rect(rect, Color(0.420, 0.300, 0.190))
			draw_rect(Rect2(base.x + 3.0, base.y + 2.0, TILE_PX - 6.0, TILE_PX - 4.0), Color(0.480, 0.330, 0.200))
			draw_line(base + Vector2(16.0, 2.0), base + Vector2(16.0, 30.0), Color(0.300, 0.200, 0.120), 1.5)
			draw_line(base + Vector2(3.0, 16.0), base + Vector2(29.0, 16.0), Color(0.300, 0.200, 0.120), 1.5)
			draw_circle(base + Vector2(12.0, 12.0), 1.6, Color(0.860, 0.700, 0.360))
			draw_circle(base + Vector2(20.0, 12.0), 1.6, Color(0.860, 0.700, 0.360))
		"bookshelf":
			draw_rect(rect, Color(0.420, 0.300, 0.190))
			draw_rect(Rect2(base.x + 2.0, base.y + 2.0, TILE_PX - 4.0, TILE_PX - 4.0), Color(0.300, 0.200, 0.120))
			for row_i in 2:
				var sy := base.y + 5.0 + float(row_i) * 12.0
				draw_rect(Rect2(base.x + 4.0, sy, TILE_PX - 8.0, 10.0), Color(0.200, 0.140, 0.090))
				var cols := [Color(0.640, 0.300, 0.260), Color(0.300, 0.480, 0.520), Color(0.700, 0.600, 0.320), Color(0.420, 0.520, 0.360)]
				for bi in 5:
					var bx := base.x + 5.0 + float(bi) * 4.6
					draw_rect(Rect2(bx, sy + 1.0, 3.6, 8.0), cols[(bi + row_i) % cols.size()])
		"stove":
			draw_rect(rect, Color(0.420, 0.300, 0.190))
			draw_rect(Rect2(base.x + 3.0, base.y + 4.0, TILE_PX - 6.0, TILE_PX - 8.0), Color(0.430, 0.400, 0.370))
			draw_rect(Rect2(base.x + 8.0, base.y + 14.0, 16.0, 12.0), Color(0.140, 0.100, 0.080))
			var glow := 0.55 + 0.25 * sin(_time * 6.0 + float(tx))
			draw_circle(base + Vector2(16.0, 21.0), 5.0, Color(0.950, 0.520, 0.200, glow))
			draw_circle(base + Vector2(16.0, 22.0), 2.5, Color(1.0, 0.820, 0.420, 0.85))
			draw_line(base + Vector2(6.0, 8.0), base + Vector2(26.0, 8.0), Color(0.560, 0.530, 0.490), 2.5)
		"barrel":
			draw_rect(rect, Color(0.420, 0.300, 0.190))
			draw_circle(base + Vector2(16.0, 18.0), 11.0, Color(0.460, 0.320, 0.190))
			draw_arc(base + Vector2(16.0, 18.0), 11.0, 0.0, TAU, 20, Color(0.260, 0.180, 0.110), 1.5, true)
			draw_line(base + Vector2(6.0, 13.0), base + Vector2(26.0, 13.0), Color(0.560, 0.540, 0.500), 2.0)
			draw_line(base + Vector2(6.0, 23.0), base + Vector2(26.0, 23.0), Color(0.560, 0.540, 0.500), 2.0)
		"crate":
			draw_rect(rect, Color(0.420, 0.300, 0.190))
			draw_rect(Rect2(base.x + 5.0, base.y + 5.0, TILE_PX - 10.0, TILE_PX - 10.0), Color(0.580, 0.420, 0.250))
			draw_rect(Rect2(base.x + 5.0, base.y + 5.0, TILE_PX - 10.0, TILE_PX - 10.0), Color(0.330, 0.230, 0.130), false, 1.5)
			draw_line(base + Vector2(5.0, 5.0), base + Vector2(27.0, 27.0), Color(0.330, 0.230, 0.130), 1.5)
			draw_line(base + Vector2(27.0, 5.0), base + Vector2(5.0, 27.0), Color(0.330, 0.230, 0.130), 1.5)
		"pot":
			draw_rect(rect, Color(0.420, 0.300, 0.190))
			draw_circle(base + Vector2(16.0, 19.0), 9.0, Color(0.520, 0.330, 0.260))
			draw_rect(Rect2(base.x + 11.0, base.y + 7.0, 10.0, 5.0), Color(0.620, 0.420, 0.320))
			draw_arc(base + Vector2(16.0, 19.0), 9.0, 0.0, TAU, 20, Color(0.300, 0.180, 0.140), 1.5, true)
		"window":
			draw_rect(rect, Color(0.150, 0.130, 0.115))
			draw_rect(Rect2(base.x + 4.0, base.y + 4.0, TILE_PX - 8.0, TILE_PX - 8.0), Color(0.420, 0.330, 0.220))
			draw_rect(Rect2(base.x + 7.0, base.y + 7.0, TILE_PX - 14.0, TILE_PX - 14.0), Color(0.240, 0.340, 0.420))
			draw_line(base + Vector2(16.0, 7.0), base + Vector2(16.0, 25.0), Color(0.420, 0.330, 0.220), 2.0)
			draw_line(base + Vector2(7.0, 16.0), base + Vector2(25.0, 16.0), Color(0.420, 0.330, 0.220), 2.0)
		"counter":
			draw_rect(rect, Color(0.420, 0.300, 0.190))
			draw_rect(Rect2(base.x, base.y + 4.0, TILE_PX, 12.0), Color(0.620, 0.460, 0.280))
			draw_rect(Rect2(base.x, base.y + 16.0, TILE_PX, 16.0), Color(0.460, 0.330, 0.200))
			draw_line(base + Vector2(0.0, 4.0), base + Vector2(TILE_PX, 4.0), Color(0.360, 0.250, 0.150), 1.5)
			draw_line(base + Vector2(0.0, 16.0), base + Vector2(TILE_PX, 16.0), Color(0.300, 0.200, 0.120), 1.5)
		"herbs":
			for i in 4:
				var hx := base.x + 6.0 + float((i * 7 + (h % 5)))
				var hy := base.y + 10.0 + float((i % 2) * 8)
				draw_line(Vector2(hx, hy), Vector2(hx, hy - 8.0), Color(0.300, 0.520, 0.300), 1.8)
				draw_circle(Vector2(hx, hy - 9.0), 2.6, Color(0.520, 0.720, 0.420))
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
	var scale_h := 0.0
	if def_id.begins_with("enemy.disciple_"):
		_person(5 if def_id.ends_with("jianhe") else 4,sp,66,Color("ffbaac"))
		scale_h = 54.0
	else:
		scale_h = _draw_enemy_sprite(def_id, sp, flash)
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
	# 五行灵印徽记：位于血条右上方，颜色 + 汉字双重编码。
	var mark_v: Variant = ent.get("mark", null)
	if mark_v is Dictionary:
		var md: Dictionary = mark_v
		var mel := str(md.get("element", ""))
		if mel != "":
			var mcol := DhxTheme.element_color(mel)
			var mc := Vector2(sp.x + bar_w * 0.5 + 11.0, bar_y - 5.0)
			draw_circle(mc, 9.0, Color(0.060, 0.052, 0.045, 0.92))
			draw_arc(mc, 9.0, 0.0, TAU, 24, mcol, 2.0, true)
			_draw_centered(DhxTheme.element_label(mel), mc.x, mc.y + 4.5, 12, mcol.lightened(0.25))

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
		"enemy.ember_fox":
			tex = _tex_bat
			fw = 46
			fh = 30
			target_h = 48.0
		"enemy.iron_golem":
			tex = _tex_turtle
			fw = 44
			fh = 26
			target_h = 56.0
		"enemy.disciple_jianhe":
			tex = _tex_slime
			fw = 44
			fh = 30
			target_h = 48.0
		"enemy.disciple_tiangong":
			tex = _tex_turtle
			fw = 44
			fh = 26
			target_h = 52.0
		"enemy.disciple_bailu":
			tex = _tex_bee
			fw = 36
			fh = 34
			target_h = 48.0
		"enemy.disciple_wanshou":
			tex = _tex_mushroom
			fw = 32
			fh = 32
			target_h = 48.0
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
		"enemy.ember_fox":
			# 赤焰妖狐：火尾、尖耳、橙红灵体与明亮灵火（M2.1 五行异兽）
			draw_circle(sp + Vector2(-15.0, -8.0), 8.0, Color(0.72, 0.20, 0.10, 0.95))
			draw_circle(sp + Vector2(-21.0, -15.0), 6.0, Color(0.95, 0.42, 0.14, 0.95))
			draw_circle(sp + Vector2(-25.0, -22.0), 4.0, Color(1.0, 0.76, 0.32, 0.95))
			draw_circle(sp + Vector2(0.0, 4.0), 10.5, Color(0.80, 0.29, 0.12))
			draw_circle(sp + Vector2(7.0, -4.0), 8.0, Color(0.90, 0.38, 0.15))
			draw_colored_polygon(PackedVector2Array([sp + Vector2(0.0, -8.0), sp + Vector2(2.0, -21.0), sp + Vector2(8.0, -10.0)]), Color(0.82, 0.26, 0.11))
			draw_colored_polygon(PackedVector2Array([sp + Vector2(9.0, -8.0), sp + Vector2(14.0, -20.0), sp + Vector2(16.0, -6.0)]), Color(0.82, 0.26, 0.11))
			draw_circle(sp + Vector2(10.0, -1.0), 4.5, Color(0.98, 0.72, 0.45))
			draw_circle(sp + Vector2(12.0, -4.0), 1.8, Color(1.0, 0.95, 0.55))
			draw_circle(sp + Vector2(2.0, 4.0), 2.4, Color(1.0, 0.78, 0.30, 0.80))
			return 24.0
		"enemy.iron_golem":
			# 玄铁残傀：宽肩重甲、金属裂纹与幽蓝傀心
			draw_rect(Rect2(sp.x - 15.0, sp.y + 5.0, 12.0, 17.0), Color(0.22, 0.26, 0.29))
			draw_rect(Rect2(sp.x + 3.0, sp.y + 5.0, 12.0, 17.0), Color(0.22, 0.26, 0.29))
			draw_colored_polygon(PackedVector2Array([
				sp + Vector2(-20.0, -10.0), sp + Vector2(-12.0, -22.0), sp + Vector2(12.0, -22.0),
				sp + Vector2(20.0, -10.0), sp + Vector2(17.0, 10.0), sp + Vector2(-17.0, 10.0),
			]), Color(0.32, 0.36, 0.39))
			draw_colored_polygon(PackedVector2Array([
				sp + Vector2(-23.0, -15.0), sp + Vector2(-10.0, -17.0), sp + Vector2(-10.0, -6.0), sp + Vector2(-24.0, -5.0),
			]), Color(0.40, 0.44, 0.47))
			draw_colored_polygon(PackedVector2Array([
				sp + Vector2(23.0, -15.0), sp + Vector2(10.0, -17.0), sp + Vector2(10.0, -6.0), sp + Vector2(24.0, -5.0),
			]), Color(0.40, 0.44, 0.47))
			draw_line(sp + Vector2(-16.0, -13.0), sp + Vector2(-4.0, -8.0), Color(0.16, 0.19, 0.21), 2.0)
			draw_line(sp + Vector2(16.0, -13.0), sp + Vector2(4.0, -8.0), Color(0.16, 0.19, 0.21), 2.0)
			draw_circle(sp + Vector2(0.0, 0.0), 7.0, Color(0.28, 0.70, 0.88, 0.32))
			draw_circle(sp + Vector2(0.0, 0.0), 3.4, Color(0.68, 0.94, 1.0))
			draw_circle(sp + Vector2(-5.0, -12.0), 1.9, Color(0.96, 0.76, 0.32))
			draw_circle(sp + Vector2(5.0, -12.0), 1.9, Color(0.96, 0.76, 0.32))
			return 30.0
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
	_person(PEOPLE_IDS.get(def_id,1),sp,63)
	_draw_centered(str(ent.get("name", ent.get("label", ""))), sp.x, sp.y + 32.0, 13, DhxTheme.PAPER)
	var act := str(ent.get("activity", ""))
	if act != "":
		_draw_centered(act, sp.x, sp.y + 46.0, 11, DhxTheme.PAPER_DIM)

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
	elif ikind == "gather":
		var spent := str(ent.get("state","")) == "regrowing"
		var stone := str(ent.get("def_id","")) in ["gather.quartz","gather.vein"]
		var c := Color("999884") if spent else Color("84edff") if stone else Color("d0fc90")
		draw_circle(sp+Vector2(0,6),14,Color("203b3c95"))
		for i in range(-2,3):
			var top := sp+Vector2(i*7,-22+abs(i)*5) * (0.45 if spent else 1.0)
			draw_colored_polygon(PackedVector2Array([sp+Vector2(-5,7),top,sp+Vector2(6,7)]),c.darkened(abs(i)*0.17))
			if not spent:
				draw_circle(top,2+pulse,Color("ecfffd") if stone else Color("ffcfa0"))
		_draw_centered(str(ent.get("name","")),sp.x,sp.y+27,13,c)
	elif str(ent.get("def_id","")).begins_with("disciple."):
		_person(absi(str(ent.def_id).hash()) % 6,sp,60)
	elif str(ent.get("def_id","")).begins_with("adept."):
		_person(3 if ent.def_id == "adept.jianhe" else 2,sp,62)
	elif str(ent.get("def_id","")).begins_with("sect."):
		_person(5 if ent.def_id == "sect.jianhe" else 4,sp,66)
		_draw_centered(str(ent.name),sp.x,sp.y+33,14,DhxTheme.GOLD)
	elif ikind == "door" and map_data.get("id") == "map.shidengdu":
		draw_polyline(PackedVector2Array([sp+Vector2(-7,2),sp+Vector2(0,-5),sp+Vector2(7,2)]),DhxTheme.GOLD,3)
		_draw_centered(str(ent.name),sp.x,sp.y+20,14,DhxTheme.GOLD)
	elif ikind == "door":
		# 木门：门框 + 门扇 + 铜环
		draw_rect(Rect2(sp.x - 14.0, sp.y - 18.0, 28.0, 36.0), Color(0.300, 0.200, 0.120))
		draw_rect(Rect2(sp.x - 11.0, sp.y - 15.0, 22.0, 32.0), Color(0.520, 0.360, 0.210))
		draw_line(sp + Vector2(0.0, -15.0), sp + Vector2(0.0, 17.0), Color(0.300, 0.200, 0.120), 1.5)
		draw_circle(sp + Vector2(4.0, 2.0), 2.2, Color(0.860, 0.700, 0.360))
		_draw_centered(str(ent.get("name", ent.get("label", "门"))), sp.x, sp.y - 26.0, 13, DhxTheme.GOLD)
	elif ikind == "alchemy_furnace":
		# 青铜丹炉：三足、炉腹、炉盖与一炉幽青丹火。
		draw_circle(sp + Vector2(0.0, 18.0), 17.0, Color(0.0, 0.0, 0.0, 0.28))
		for lx in [-11.0, 0.0, 11.0]:
			draw_line(sp + Vector2(lx, 8.0), sp + Vector2(lx * 1.15, 19.0), Color(0.42, 0.30, 0.16), 3.0)
		draw_circle(sp + Vector2(0.0, 0.0), 15.0, Color(0.33, 0.42, 0.38))
		draw_circle(sp + Vector2(-3.0, -3.0), 10.0, Color(0.48, 0.58, 0.50, 0.72))
		draw_arc(sp + Vector2(0.0, 0.0), 15.0, 0.0, TAU, 26, DhxTheme.BRONZE, 2.5, true)
		draw_rect(Rect2(sp.x - 17.0, sp.y - 18.0, 34.0, 5.0), Color(0.62, 0.48, 0.24))
		draw_circle(sp + Vector2(0.0, -23.0), 4.0, Color(0.62, 0.48, 0.24))
		var ember := 2.0 + pulse * 2.0
		draw_circle(sp + Vector2(0.0, 2.0), ember, Color(0.52, 0.95, 0.76, 0.9))
		_draw_centered(str(ent.get("name", "丹炉")), sp.x, sp.y - 31.0, 13, DhxTheme.JADE_BRIGHT)
	elif ikind == "forge":
		# 锻炉：石砌炉膛、暗铁砧面与橘红炉火。
		draw_circle(sp + Vector2(0.0, 18.0), 18.0, Color(0.0, 0.0, 0.0, 0.30))
		draw_rect(Rect2(sp.x - 18.0, sp.y - 4.0, 36.0, 21.0), Color(0.29, 0.26, 0.24))
		draw_rect(Rect2(sp.x - 18.0, sp.y - 4.0, 36.0, 21.0), Color(0.45, 0.38, 0.32), false, 1.5)
		draw_circle(sp + Vector2(0.0, 8.0), 8.0 + pulse * 1.5, Color(0.98, 0.48, 0.18, 0.92))
		draw_circle(sp + Vector2(0.0, 10.0), 4.0, Color(1.0, 0.82, 0.36, 0.95))
		draw_rect(Rect2(sp.x - 20.0, sp.y - 11.0, 40.0, 7.0), Color(0.24, 0.25, 0.27))
		draw_rect(Rect2(sp.x - 12.0, sp.y - 6.0, 24.0, 4.0), Color(0.18, 0.19, 0.21))
		_draw_centered(str(ent.get("name", "锻炉")), sp.x, sp.y - 22.0, 13, DhxTheme.GOLD)
	elif str(ent.get("def_id","")) == "altar.wuting":
		_draw_centered(str(ent.name),sp.x,sp.y-60,14,DhxTheme.JADE_BRIGHT)
	elif str(ent.get("def_id","")) == "stele.wuting":
		draw_rect(Rect2(sp.x-20,sp.y+10,40,7),Color("455454"))
		draw_rect(Rect2(sp.x-13,sp.y-33,26,44),Color("364847"))
		draw_rect(Rect2(sp.x-11,sp.y-31,22,40),Color("88a09a"),false,2)
		for j in 5:
			draw_line(sp+Vector2(-6,-24+j*6),sp+Vector2(4+j%3,-26+j*6),DhxTheme.GOLD,1.5)
		_draw_centered(str(ent.name),sp.x,sp.y+32,14,DhxTheme.GOLD)
	elif ikind == "sign":
		draw_rect(Rect2(sp.x - 12.0, sp.y - 14.0, 24.0, 16.0), Color(0.560, 0.440, 0.280))
		draw_rect(Rect2(sp.x - 12.0, sp.y - 14.0, 24.0, 16.0), DhxTheme.BRONZE, false, 1.5)
		draw_rect(Rect2(sp.x - 2.0, sp.y + 2.0, 4.0, 14.0), Color(0.320, 0.240, 0.160))
		_draw_centered(str(ent.get("name", ent.get("label", "石碑"))), sp.x, sp.y - 22.0, 12, DhxTheme.PAPER_DIM)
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
		_person(0,sp,69)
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
	var by := sp.y - 55.0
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
			var col: Color = ef.get("color", Color(1.0, 0.45, 0.15))
			var hot := col.lightened(0.30)
			draw_circle(c, r, Color(col.r, col.g, col.b, 0.30 * a))
			draw_circle(c, r * 0.60, Color(hot.r, hot.g, hot.b, 0.38 * a))
			draw_arc(c, r, 0.0, TAU, 44, Color(col.r, col.g, col.b, 0.90 * a), 3.0, true)
			if t < 0.55:
				_draw_centered("爆炸", c.x, c.y - 6.0, 18, Color(1.0, 0.85, 0.60, a))
		elif kind == "beam":
			var start := (ef.get("from", Vector2.ZERO) as Vector2) - _camera
			var finish := (ef.get("to", Vector2.ZERO) as Vector2) - _camera
			var w := float(ef.get("width", 18.0))
			var bc: Color = ef.get("color", Color(0.95, 0.88, 0.62))
			var fade := clampf(ttl / max_ttl, 0.0, 1.0)
			draw_line(start, finish, Color(bc.r, bc.g, bc.b, 0.22 * fade), w * 2.5)
			draw_line(start, finish, Color(bc.r, bc.g, bc.b, 0.86 * fade), w)
			draw_line(start, finish, Color(1.0, 0.98, 0.90, 0.92 * fade), maxf(1.8, w * 0.30))
			draw_circle(finish, w * 0.78, Color(1.0, 0.97, 0.88, 0.62 * fade))
			draw_arc(start, w * 1.15, 0.0, TAU, 24, Color(bc.r, bc.g, bc.b, 0.75 * fade), 2.0, true)
		elif kind == "reaction":
			var rc: Color = ef.get("color", DhxTheme.JADE_BRIGHT)
			var rc_hot := rc.lightened(0.25)
			var grow := radius * (0.55 + 0.95 * t)
			var ra := 1.0 - t
			draw_arc(c, grow, 0.0, TAU, 48, Color(rc.r, rc.g, rc.b, 0.90 * ra), 3.5, true)
			draw_arc(c, grow * 0.62, -PI * 0.5 + t * 2.0, PI * 0.7 + t * 2.0, 28, Color(1.0, 0.96, 0.82, 0.78 * ra), 2.0, true)
			draw_circle(c, radius * 0.28 * (1.0 - t * 0.5), Color(rc.r, rc.g, rc.b, 0.18 * ra))
			_draw_centered(str(ef.get("label", "")), c.x, c.y - grow - 8.0, 20, Color(rc_hot.r, rc_hot.g, rc_hot.b, ra))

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

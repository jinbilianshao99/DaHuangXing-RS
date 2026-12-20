extends Control
## 技能栏槽位：快捷键 / 五行徽记 / 名称 / 灵力消耗 / 冷却遮罩 / 剩余秒数 / 就绪状态。

const DhxTheme = preload("res://scripts/theme.gd")

var skill_id := ""
var hotkey := ""
var skill_name := ""
var cost := 0
var cooldown_ticks := 0
var cooldown_remaining := 0
var is_ready := true
var mp_ok := true
var element := ""

var _lbl_hotkey: Label
var _lbl_element: Label
var _lbl_name: Label
var _lbl_cost: Label
var _lbl_state: Label
var _built := false

func _ready() -> void:
	_build()

func _build() -> void:
	if _built:
		return
	_built = true
	custom_minimum_size = Vector2(100.0, 74.0)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_lbl_hotkey = DhxTheme.label("", 12, DhxTheme.GOLD)
	_lbl_hotkey.position = Vector2(7.0, 3.0)
	_lbl_hotkey.size = Vector2(54.0, 17.0)
	add_child(_lbl_hotkey)
	_lbl_element = DhxTheme.label("", 12, DhxTheme.MUTED)
	_lbl_element.position = Vector2(68.0, 3.0)
	_lbl_element.size = Vector2(26.0, 17.0)
	_lbl_element.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	add_child(_lbl_element)
	_lbl_name = DhxTheme.label("", 14, DhxTheme.PAPER)
	_lbl_name.position = Vector2(3.0, 19.0)
	_lbl_name.size = Vector2(94.0, 21.0)
	_lbl_name.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_lbl_name.clip_text = true
	add_child(_lbl_name)
	_lbl_state = DhxTheme.label("", 18, Color(1.0, 0.92, 0.80))
	_lbl_state.position = Vector2(3.0, 39.0)
	_lbl_state.size = Vector2(94.0, 21.0)
	_lbl_state.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	add_child(_lbl_state)
	_lbl_cost = DhxTheme.label("", 11, DhxTheme.JADE_BRIGHT)
	_lbl_cost.position = Vector2(3.0, 58.0)
	_lbl_cost.size = Vector2(94.0, 14.0)
	_lbl_cost.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	add_child(_lbl_cost)

func update_from(skill: Dictionary, mp: int) -> void:
	if not _built:
		_build()
	skill_id = str(skill.get("id", ""))
	hotkey = str(skill.get("hotkey", ""))
	skill_name = str(skill.get("name", ""))
	cost = int(skill.get("mana_cost", 0))
	cooldown_ticks = int(skill.get("cooldown_ticks", 0))
	cooldown_remaining = int(skill.get("cooldown_remaining", 0))
	is_ready = bool(skill.get("ready", true))
	var el: Variant = skill.get("element", null)
	element = "" if el == null else str(el)
	mp_ok = mp >= cost
	if skill_name == "":
		_lbl_hotkey.text = ""
		_lbl_element.text = ""
		_lbl_name.text = "—"
		_lbl_state.text = ""
		_lbl_cost.text = ""
		queue_redraw()
		return
	_lbl_hotkey.text = hotkey
	if element != "":
		_lbl_element.text = DhxTheme.element_label(element)
		_lbl_element.add_theme_color_override("font_color", DhxTheme.element_color(element).lightened(0.15))
	else:
		_lbl_element.text = "无"
		_lbl_element.add_theme_color_override("font_color", DhxTheme.MUTED)
	_lbl_name.text = skill_name
	_lbl_cost.text = ("灵力 %d" % cost) if cost > 0 else "无消耗"
	if not is_ready and cooldown_remaining > 0:
		_lbl_state.text = "%.1f" % (float(cooldown_remaining) / 60.0)
		_lbl_state.add_theme_font_size_override("font_size", 18)
		_lbl_state.add_theme_color_override("font_color", Color(1.0, 0.92, 0.80))
	elif not mp_ok:
		_lbl_state.text = "灵力不足"
		_lbl_state.add_theme_font_size_override("font_size", 12)
		_lbl_state.add_theme_color_override("font_color", DhxTheme.CINNABAR)
	else:
		_lbl_state.text = "就绪"
		_lbl_state.add_theme_font_size_override("font_size", 12)
		_lbl_state.add_theme_color_override("font_color", DhxTheme.JADE_BRIGHT)
	queue_redraw()

func _draw() -> void:
	var rect := Rect2(Vector2.ZERO, size)
	var active := is_ready and mp_ok
	var border := DhxTheme.JADE if active else (DhxTheme.CINNABAR_DARK if (is_ready and not mp_ok) else DhxTheme.BRONZE_DIM)
	var bg := Color(0.110, 0.145, 0.120, 0.95) if active else Color(0.095, 0.088, 0.078, 0.95)
	draw_style_box(DhxTheme.box(bg, border, 2 if active else 1, 5, 0.0), rect)
	if element != "":
		draw_rect(Rect2(6.0, 2.0, size.x - 12.0, 2.0), DhxTheme.element_color(element))
	if cooldown_remaining > 0 and cooldown_ticks > 0:
		var frac := clampf(float(cooldown_remaining) / float(cooldown_ticks), 0.0, 1.0)
		var h := size.y * frac
		draw_rect(Rect2(1.0, size.y - h, size.x - 2.0, maxf(0.0, h - 1.0)), Color(0.02, 0.02, 0.03, 0.60))
		draw_rect(Rect2(0.0, size.y - 4.0, size.x, 4.0), Color(0.05, 0.05, 0.05, 0.65))
		draw_rect(Rect2(0.0, size.y - 4.0, size.x * (1.0 - frac), 4.0), DhxTheme.JADE)
	elif active:
		draw_rect(Rect2(4.0, size.y - 3.0, size.x - 8.0, 2.0), DhxTheme.JADE_BRIGHT)

extends RefCounted
## 宣纸/墨色/玉色/古铜 视觉主题、StyleBox 工厂与锚点布局辅助。
## 所有界面共用此处的配色与控件工厂，避免散落的魔法色值。

const INK := Color(0.075, 0.070, 0.062)
const INK_DEEP := Color(0.045, 0.042, 0.038)
const INK_PANEL := Color(0.105, 0.094, 0.082, 0.95)
const INK_PANEL_SOLID := Color(0.105, 0.094, 0.082)
const ROW_BG := Color(0.135, 0.120, 0.100, 0.92)
const PAPER := Color(0.925, 0.878, 0.760)
const PAPER_DIM := Color(0.745, 0.694, 0.584)
const PAPER_INK := Color(0.165, 0.137, 0.105)
const PAPER_INK_DIM := Color(0.360, 0.310, 0.245)
const PAPER_SCROLL := Color(0.898, 0.847, 0.722)
const PAPER_SCROLL_LIGHT := Color(0.945, 0.906, 0.800)
const JADE := Color(0.373, 0.659, 0.541)
const JADE_BRIGHT := Color(0.565, 0.839, 0.706)
const JADE_DARK := Color(0.157, 0.322, 0.263)
const BRONZE := Color(0.725, 0.541, 0.290)
const BRONZE_DIM := Color(0.416, 0.310, 0.161)
const CINNABAR := Color(0.800, 0.290, 0.220)
const CINNABAR_DARK := Color(0.420, 0.120, 0.100)
const GOLD := Color(0.914, 0.757, 0.412)
const MUTED := Color(0.639, 0.588, 0.506)

static func box(bg: Color, border: Color, width: int = 1, radius: int = 4, margin: float = 0.0) -> StyleBoxFlat:
	var sb := StyleBoxFlat.new()
	sb.bg_color = bg
	sb.border_color = border
	sb.set_border_width_all(width)
	sb.set_corner_radius_all(radius)
	if margin > 0.0:
		sb.set_content_margin_all(margin)
	return sb

static func line_box(color: Color, thickness: int = 1) -> StyleBoxLine:
	var sb := StyleBoxLine.new()
	sb.color = color
	sb.thickness = thickness
	return sb

static func bar_bg() -> StyleBoxFlat:
	return box(Color(0.045, 0.040, 0.035, 0.92), Color(0.260, 0.225, 0.180), 1, 3, 0.0)

static func bar_fill(color: Color) -> StyleBoxFlat:
	return box(color, color.lightened(0.22), 0, 3, 0.0)

static func apply_bar(bar: ProgressBar, fill: Color) -> void:
	bar.show_percentage = false
	bar.add_theme_stylebox_override("background", bar_bg())
	bar.add_theme_stylebox_override("fill", bar_fill(fill))

static func label(text: String, size: int = 16, color: Color = PAPER) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", color)
	return l

static func paper_label(text: String, size: int = 16, color: Color = PAPER_INK) -> Label:
	return label(text, size, color)

static func button(text: String, variation: String = "", min_width: float = 0.0) -> Button:
	var b := Button.new()
	b.text = text
	if variation != "":
		b.theme_type_variation = StringName(variation)
	if min_width > 0.0:
		b.custom_minimum_size = Vector2(min_width, 0.0)
	return b

static func vbox(sep: int = 8) -> VBoxContainer:
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", sep)
	return v

static func hbox(sep: int = 8) -> HBoxContainer:
	var h := HBoxContainer.new()
	h.add_theme_constant_override("separation", sep)
	return h

static func spacer() -> Control:
	var c := Control.new()
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.size_flags_vertical = Control.SIZE_EXPAND_FILL
	c.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return c

static func hspacer() -> Control:
	var c := Control.new()
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return c

static func separator() -> HSeparator:
	var s := HSeparator.new()
	return s

static func panel(variation: String = "") -> PanelContainer:
	var p := PanelContainer.new()
	if variation != "":
		p.theme_type_variation = StringName(variation)
	return p

static func row_panel(selected: bool = false) -> PanelContainer:
	var p := PanelContainer.new()
	if selected:
		p.add_theme_stylebox_override("panel", box(Color(0.20, 0.26, 0.21, 0.96), JADE, 2, 4, 10.0))
	else:
		p.add_theme_stylebox_override("panel", box(ROW_BG, Color(0.30, 0.26, 0.21, 0.9), 1, 4, 10.0))
	return p

# ---------------------------------------------------------------------------
# 锚点布局辅助（相对 1280x720 逻辑画布，随窗口缩放）
# ---------------------------------------------------------------------------

static func place_top_left(c: Control, x: float, y: float, w: float, h: float) -> void:
	c.anchor_left = 0.0
	c.anchor_top = 0.0
	c.anchor_right = 0.0
	c.anchor_bottom = 0.0
	c.offset_left = x
	c.offset_top = y
	c.offset_right = x + w
	c.offset_bottom = y + h
	c.grow_horizontal = Control.GROW_DIRECTION_END
	c.grow_vertical = Control.GROW_DIRECTION_END

static func place_top_right(c: Control, right_margin: float, y: float, w: float, h: float) -> void:
	c.anchor_left = 1.0
	c.anchor_top = 0.0
	c.anchor_right = 1.0
	c.anchor_bottom = 0.0
	c.offset_left = -right_margin - w
	c.offset_right = -right_margin
	c.offset_top = y
	c.offset_bottom = y + h
	c.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	c.grow_vertical = Control.GROW_DIRECTION_END

static func place_top_center(c: Control, y: float, w: float, h: float) -> void:
	c.anchor_left = 0.5
	c.anchor_right = 0.5
	c.anchor_top = 0.0
	c.anchor_bottom = 0.0
	c.offset_left = -w * 0.5
	c.offset_right = w * 0.5
	c.offset_top = y
	c.offset_bottom = y + h
	c.grow_horizontal = Control.GROW_DIRECTION_BOTH
	c.grow_vertical = Control.GROW_DIRECTION_END

static func place_bottom_center(c: Control, bottom_margin: float, w: float, h: float) -> void:
	c.anchor_left = 0.5
	c.anchor_right = 0.5
	c.anchor_top = 1.0
	c.anchor_bottom = 1.0
	c.offset_left = -w * 0.5
	c.offset_right = w * 0.5
	c.offset_bottom = -bottom_margin
	c.offset_top = -bottom_margin - h
	c.grow_horizontal = Control.GROW_DIRECTION_BOTH
	c.grow_vertical = Control.GROW_DIRECTION_BEGIN

static func place_bottom_left(c: Control, x: float, bottom_margin: float, w: float, h: float) -> void:
	c.anchor_left = 0.0
	c.anchor_top = 1.0
	c.anchor_right = 0.0
	c.anchor_bottom = 1.0
	c.offset_left = x
	c.offset_right = x + w
	c.offset_bottom = -bottom_margin
	c.offset_top = -bottom_margin - h
	c.grow_horizontal = Control.GROW_DIRECTION_END
	c.grow_vertical = Control.GROW_DIRECTION_BEGIN

# ---------------------------------------------------------------------------
# 主题构建
# ---------------------------------------------------------------------------

static func make_theme() -> Theme:
	var t := Theme.new()
	t.default_font_size = 16

	t.set_color("font_color", "Label", PAPER)
	t.set_font_size("font_size", "Label", 16)

	# Button 基础（墨底古铜边）
	t.set_stylebox("normal", "Button", box(Color(0.145, 0.128, 0.108, 0.96), BRONZE_DIM, 1, 4, 10.0))
	t.set_stylebox("hover", "Button", box(Color(0.205, 0.180, 0.150, 0.98), BRONZE, 2, 4, 10.0))
	t.set_stylebox("pressed", "Button", box(JADE_DARK, JADE, 2, 4, 10.0))
	t.set_stylebox("disabled", "Button", box(Color(0.110, 0.100, 0.090, 0.72), Color(0.270, 0.240, 0.200), 1, 4, 10.0))
	t.set_stylebox("focus", "Button", box(Color(0.0, 0.0, 0.0, 0.0), JADE_BRIGHT, 2, 4, 10.0))
	t.set_color("font_color", "Button", PAPER)
	t.set_color("font_hover_color", "Button", Color(1.0, 0.97, 0.88))
	t.set_color("font_pressed_color", "Button", Color(0.94, 1.0, 0.96))
	t.set_color("font_focus_color", "Button", PAPER)
	t.set_color("font_hover_pressed_color", "Button", Color(0.94, 1.0, 0.96))
	t.set_color("font_disabled_color", "Button", Color(0.46, 0.43, 0.38))
	t.set_font_size("font_size", "Button", 16)

	# PrimaryButton：玉色主行动
	t.set_type_variation("PrimaryButton", "Button")
	t.set_stylebox("normal", "PrimaryButton", box(JADE_DARK, JADE, 2, 5, 12.0))
	t.set_stylebox("hover", "PrimaryButton", box(Color(0.240, 0.470, 0.380), JADE_BRIGHT, 2, 5, 12.0))
	t.set_stylebox("pressed", "PrimaryButton", box(Color(0.200, 0.400, 0.320), JADE_BRIGHT, 2, 5, 12.0))
	t.set_stylebox("disabled", "PrimaryButton", box(Color(0.120, 0.150, 0.130, 0.72), Color(0.240, 0.300, 0.260), 1, 5, 12.0))
	t.set_stylebox("focus", "PrimaryButton", box(Color(0.0, 0.0, 0.0, 0.0), Color(0.85, 1.0, 0.92), 2, 5, 12.0))
	t.set_color("font_color", "PrimaryButton", Color(0.95, 0.99, 0.95))
	t.set_color("font_hover_color", "PrimaryButton", Color(0.05, 0.09, 0.07))
	t.set_color("font_pressed_color", "PrimaryButton", Color(0.05, 0.09, 0.07))
	t.set_color("font_focus_color", "PrimaryButton", Color(0.95, 0.99, 0.95))
	t.set_color("font_hover_pressed_color", "PrimaryButton", Color(0.05, 0.09, 0.07))
	t.set_color("font_disabled_color", "PrimaryButton", Color(0.45, 0.52, 0.47))

	# PaperButton：宣纸底墨字（建角卷轴与主菜单卷轴）
	t.set_type_variation("PaperButton", "Button")
	t.set_stylebox("normal", "PaperButton", box(PAPER_SCROLL_LIGHT, BRONZE_DIM, 1, 4, 10.0))
	t.set_stylebox("hover", "PaperButton", box(Color(0.975, 0.940, 0.850), BRONZE, 2, 4, 10.0))
	t.set_stylebox("pressed", "PaperButton", box(Color(0.820, 0.770, 0.650), BRONZE, 2, 4, 10.0))
	t.set_stylebox("disabled", "PaperButton", box(Color(0.820, 0.780, 0.690, 0.70), Color(0.56, 0.50, 0.40), 1, 4, 10.0))
	t.set_stylebox("focus", "PaperButton", box(Color(0.0, 0.0, 0.0, 0.0), JADE_DARK, 2, 4, 10.0))
	t.set_color("font_color", "PaperButton", PAPER_INK)
	t.set_color("font_hover_color", "PaperButton", Color(0.10, 0.08, 0.05))
	t.set_color("font_pressed_color", "PaperButton", Color(0.08, 0.06, 0.04))
	t.set_color("font_focus_color", "PaperButton", PAPER_INK)
	t.set_color("font_hover_pressed_color", "PaperButton", Color(0.08, 0.06, 0.04))
	t.set_color("font_disabled_color", "PaperButton", Color(0.48, 0.43, 0.35))

	# LineEdit
	t.set_stylebox("normal", "LineEdit", box(Color(0.080, 0.074, 0.064, 0.96), BRONZE_DIM, 1, 3, 8.0))
	t.set_stylebox("focus", "LineEdit", box(Color(0.080, 0.074, 0.064, 0.98), JADE, 2, 3, 8.0))
	t.set_stylebox("read_only", "LineEdit", box(Color(0.080, 0.074, 0.064, 0.60), BRONZE_DIM, 1, 3, 8.0))
	t.set_color("font_color", "LineEdit", PAPER)
	t.set_color("font_placeholder_color", "LineEdit", Color(0.550, 0.510, 0.440))
	t.set_color("caret_color", "LineEdit", JADE_BRIGHT)
	t.set_color("selection_color", "LineEdit", Color(0.373, 0.659, 0.541, 0.5))
	t.set_font_size("font_size", "LineEdit", 18)

	# PaperLineEdit：宣纸上的输入框
	t.set_type_variation("PaperLineEdit", "LineEdit")
	t.set_stylebox("normal", "PaperLineEdit", box(Color(0.965, 0.935, 0.860), BRONZE_DIM, 1, 3, 8.0))
	t.set_stylebox("focus", "PaperLineEdit", box(Color(0.985, 0.960, 0.895), JADE_DARK, 2, 3, 8.0))
	t.set_color("font_color", "PaperLineEdit", PAPER_INK)
	t.set_color("font_placeholder_color", "PaperLineEdit", Color(0.500, 0.440, 0.350))
	t.set_color("caret_color", "PaperLineEdit", Color(0.157, 0.322, 0.263))
	t.set_color("selection_color", "PaperLineEdit", Color(0.373, 0.659, 0.541, 0.45))

	# PanelContainer 基础（墨底古铜边）
	t.set_stylebox("panel", "PanelContainer", box(INK_PANEL, BRONZE_DIM, 1, 6, 14.0))

	# PaperPanel：宣纸卷轴
	t.set_type_variation("PaperPanel", "PanelContainer")
	t.set_stylebox("panel", "PaperPanel", box(PAPER_SCROLL, BRONZE, 2, 6, 22.0))

	# FlatPanel：行囊条目/槽位卡片
	t.set_type_variation("FlatPanel", "PanelContainer")
	t.set_stylebox("panel", "FlatPanel", box(ROW_BG, Color(0.300, 0.260, 0.210, 0.90), 1, 4, 10.0))

	# HUD 面板：更通透的墨底
	t.set_type_variation("HudPanel", "PanelContainer")
	t.set_stylebox("panel", "HudPanel", box(Color(0.080, 0.072, 0.062, 0.86), Color(0.416, 0.310, 0.161, 0.90), 1, 6, 12.0))

	# HSeparator
	t.set_stylebox("separator", "HSeparator", line_box(Color(0.416, 0.310, 0.161, 0.85), 1))
	t.set_constant("separation", "HSeparator", 10)
	t.set_stylebox("separator", "VSeparator", line_box(Color(0.416, 0.310, 0.161, 0.85), 1))
	t.set_constant("separation", "VSeparator", 10)

	# ProgressBar 默认（气血红，具体条可用 apply_bar 覆盖）
	t.set_stylebox("background", "ProgressBar", bar_bg())
	t.set_stylebox("fill", "ProgressBar", bar_fill(CINNABAR))

	# ScrollBar
	for sb_type in ["VScrollBar", "HScrollBar"]:
		t.set_stylebox("scroll", sb_type, box(Color(0.070, 0.064, 0.055, 0.70), Color(0.25, 0.22, 0.18), 0, 3, 0.0))
		t.set_stylebox("grabber", sb_type, box(BRONZE_DIM, BRONZE_DIM, 0, 3, 0.0))
		t.set_stylebox("grabber_highlight", sb_type, box(BRONZE, BRONZE, 0, 3, 0.0))
		t.set_stylebox("grabber_pressed", sb_type, box(BRONZE, GOLD, 0, 3, 0.0))

	# 提示
	t.set_stylebox("panel", "TooltipPanel", box(Color(0.080, 0.072, 0.062, 0.96), BRONZE, 1, 4, 8.0))
	t.set_color("font_color", "TooltipLabel", PAPER)
	t.set_font_size("font_size", "TooltipLabel", 14)

	return t

# ---------------------------------------------------------------------------
# 数据展示辅助
# ---------------------------------------------------------------------------

static func rarity_color(rarity: String) -> Color:
	match rarity:
		"uncommon":
			return JADE_BRIGHT
		"rare":
			return Color(0.560, 0.740, 0.960)
		"epic":
			return Color(0.820, 0.600, 0.950)
		"legendary":
			return GOLD
		_:
			return PAPER_DIM

static func rarity_label(rarity: String) -> String:
	match rarity:
		"uncommon":
			return "精良"
		"rare":
			return "稀有"
		"epic":
			return "史诗"
		"legendary":
			return "传说"
		_:
			return "普通"

static func element_label(element: String) -> String:
	match element:
		"metal":
			return "金"
		"wood":
			return "木"
		"water":
			return "水"
		"fire":
			return "火"
		"earth":
			return "土"
		_:
			return "无"

static func element_color(element: String) -> Color:
	match element:
		"metal":
			return Color(0.860, 0.830, 0.700)
		"wood":
			return Color(0.470, 0.780, 0.470)
		"water":
			return Color(0.420, 0.680, 0.900)
		"fire":
			return Color(0.930, 0.430, 0.260)
		"earth":
			return Color(0.760, 0.610, 0.380)
		_:
			return MUTED

static func fmt_bonuses(bonuses: Dictionary) -> String:
	var names := {
		"attack": "攻击",
		"defense": "防御",
		"max_hp": "气血",
		"max_mp": "灵力",
		"move_speed": "移速",
		"crit_bp": "暴击",
	}
	var parts := PackedStringArray()
	for key in ["attack", "defense", "max_hp", "max_mp", "move_speed", "crit_bp"]:
		var v := int(bonuses.get(key, 0))
		if v == 0:
			continue
		if key == "crit_bp":
			parts.append("暴击 +%.1f%%" % (float(v) / 100.0))
		else:
			parts.append("%s +%d" % [str(names.get(key, key)), v])
	if parts.is_empty():
		return "无加成"
	return " · ".join(parts)

static func format_unix(unix: int) -> String:
	if unix <= 0:
		return "—"
	var s := Time.get_datetime_string_from_unix_time(unix)
	if s.length() >= 16:
		return s.substr(0, 16).replace("T", " ")
	return s

static func quest_state_label(state: String) -> String:
	match state:
		"available":
			return "可接取"
		"active":
			return "进行中"
		"completed":
			return "已完成"
		"claimed":
			return "已领取"
		_:
			return state

static func quest_state_color(state: String) -> Color:
	match state:
		"available":
			return GOLD
		"active":
			return JADE_BRIGHT
		"completed":
			return Color(0.560, 0.800, 0.980)
		"claimed":
			return MUTED
		_:
			return PAPER

extends Control
## 人物创建界面：姓名 / 出身 / 年龄 / 灵根 / 五属性分配 / 随机开局。

const DhxTheme = preload("res://scripts/theme.gd")
const Backdrop = preload("res://scripts/backdrop.gd")

signal submitted(seed_value: int, profile: Dictionary)
signal back_requested

const ELEMENTS: Array[String] = ["metal", "wood", "water", "fire", "earth"]
const ELEMENT_NAMES := {
	"metal": "金",
	"wood": "木",
	"water": "水",
	"fire": "火",
	"earth": "土",
}
const ATTR_KEYS: Array[String] = ["constitution", "comprehension", "luck", "spirit_sense", "charisma"]
const ATTR_NAMES := {
	"constitution": "根骨",
	"comprehension": "悟性",
	"luck": "气运",
	"spirit_sense": "神识",
	"charisma": "气质",
}
const NAME_POOL: Array[String] = ["林青", "苏砚", "陆昭", "沈墨", "顾清和", "白芷", "江晚", "谢无咎"]
const NAME_MAX := 16

var options: Dictionary = {}
var attr_base := 50
var attr_pool := 10
var age_min := 16
var age_max := 30

var _name_edit: LineEdit
var _name_count: Label
var _age_label: Label
var _age := 18
var _origin_id := ""
var _origin_rows: Dictionary = {}
var _origin_buttons: Dictionary = {}
var _root_mode := "single"
var _root_mode_buttons: Dictionary = {}
var _element_buttons: Dictionary = {}
var _chosen: Array[String] = ["wood"]
var _root_preview: Label
var _attrs: Dictionary = {}
var _attr_value_labels: Dictionary = {}
var _attr_plus_buttons: Dictionary = {}
var _attr_minus_buttons: Dictionary = {}
var _attr_bars: Dictionary = {}
var _remaining_label: Label
var _error_label: Label
var _seed_label: Label
var _seed := 0
var _built := false

func setup(p_options: Dictionary) -> void:
	options = p_options
	attr_base = int(options.get("attribute_base", 50))
	attr_pool = int(options.get("creation_pool", 10))
	age_min = int(options.get("age_min", 16))
	age_max = int(options.get("age_max", 30))
	_age = clampi(18, age_min, age_max)
	_attrs = {}
	for key in ATTR_KEYS:
		_attrs[key] = attr_base
	var origins: Array = options.get("origins", [])
	if not origins.is_empty():
		_origin_id = str(origins[0].get("id", ""))
	_seed = absi(randi()) % 2147483646 + 1

func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_STOP
	if not _built:
		_build()

func _build() -> void:
	_built = true
	var bg = Backdrop.new()
	bg.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(bg)

	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	margin.add_theme_constant_override("margin_left", 18)
	margin.add_theme_constant_override("margin_right", 18)
	margin.add_theme_constant_override("margin_top", 16)
	margin.add_theme_constant_override("margin_bottom", 16)
	add_child(margin)

	var center := CenterContainer.new()
	margin.add_child(center)

	var paper := PanelContainer.new()
	paper.theme_type_variation = &"PaperPanel"
	paper.custom_minimum_size = Vector2(1160.0, 0.0)
	center.add_child(paper)

	var main := DhxTheme.vbox(10)
	paper.add_child(main)

	# 标题栏
	var header := DhxTheme.hbox(12)
	main.add_child(header)
	header.add_child(DhxTheme.paper_label("踏入大荒", 32, DhxTheme.PAPER_INK))
	header.add_child(DhxTheme.paper_label("人物创建", 18, DhxTheme.PAPER_INK_DIM))
	header.add_child(DhxTheme.hspacer())
	_seed_label = DhxTheme.paper_label("", 14, DhxTheme.PAPER_INK_DIM)
	header.add_child(_seed_label)
	var back_btn := DhxTheme.button("返回主菜单", "PaperButton")
	back_btn.pressed.connect(_on_back)
	header.add_child(back_btn)
	main.add_child(DhxTheme.separator())

	# 双栏主体
	var columns := DhxTheme.hbox(22)
	main.add_child(columns)
	columns.size_flags_vertical = Control.SIZE_EXPAND_FILL

	var left := DhxTheme.vbox(8)
	left.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left.size_flags_stretch_ratio = 1.05
	columns.add_child(left)
	_build_name_row(left)
	_build_age_row(left)
	_build_origin_section(left)

	var vsep := VSeparator.new()
	columns.add_child(vsep)

	var right := DhxTheme.vbox(8)
	right.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	columns.add_child(right)
	_build_root_section(right)
	_build_attr_section(right)

	main.add_child(DhxTheme.separator())

	# 底部操作栏
	var footer := DhxTheme.hbox(12)
	main.add_child(footer)
	_error_label = DhxTheme.paper_label("", 15, DhxTheme.PAPER_INK_DIM)
	_error_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_error_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	footer.add_child(_error_label)
	var random_btn := DhxTheme.button("随机开局", "PaperButton", 110.0)
	random_btn.tooltip_text = "随机姓名、出身、年龄、灵根与属性分配，并生成新的世界种子"
	random_btn.pressed.connect(randomize_all)
	footer.add_child(random_btn)
	var submit_btn := DhxTheme.button("踏入大荒", "PrimaryButton", 170.0)
	submit_btn.custom_minimum_size = Vector2(170.0, 44.0)
	submit_btn.pressed.connect(_on_submit)
	footer.add_child(submit_btn)

	_refresh_all()
	_show_hint()

func _build_name_row(parent: VBoxContainer) -> void:
	var row := DhxTheme.hbox(10)
	parent.add_child(row)
	var lbl := DhxTheme.paper_label("姓名", 18, DhxTheme.PAPER_INK)
	lbl.custom_minimum_size = Vector2(64.0, 0.0)
	row.add_child(lbl)
	_name_edit = LineEdit.new()
	_name_edit.theme_type_variation = &"PaperLineEdit"
	_name_edit.max_length = NAME_MAX
	_name_edit.placeholder_text = "输入 1–16 字姓名"
	_name_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_name_edit.custom_minimum_size = Vector2(0.0, 38.0)
	_name_edit.text_changed.connect(_on_name_changed)
	row.add_child(_name_edit)
	_name_count = DhxTheme.paper_label("0/16", 14, DhxTheme.PAPER_INK_DIM)
	_name_count.custom_minimum_size = Vector2(44.0, 0.0)
	_name_count.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	row.add_child(_name_count)

func _build_age_row(parent: VBoxContainer) -> void:
	var row := DhxTheme.hbox(10)
	parent.add_child(row)
	var lbl := DhxTheme.paper_label("年龄", 18, DhxTheme.PAPER_INK)
	lbl.custom_minimum_size = Vector2(64.0, 0.0)
	row.add_child(lbl)
	var minus_btn := DhxTheme.button("−", "PaperButton")
	minus_btn.custom_minimum_size = Vector2(40.0, 34.0)
	minus_btn.pressed.connect(_change_age.bind(-1))
	row.add_child(minus_btn)
	_age_label = DhxTheme.paper_label("", 20, DhxTheme.PAPER_INK)
	_age_label.custom_minimum_size = Vector2(76.0, 0.0)
	_age_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	row.add_child(_age_label)
	var plus_btn := DhxTheme.button("＋", "PaperButton")
	plus_btn.custom_minimum_size = Vector2(40.0, 34.0)
	plus_btn.pressed.connect(_change_age.bind(1))
	row.add_child(plus_btn)
	row.add_child(DhxTheme.paper_label("（%d–%d 岁）" % [age_min, age_max], 14, DhxTheme.PAPER_INK_DIM))

func _build_origin_section(parent: VBoxContainer) -> void:
	parent.add_child(DhxTheme.paper_label("出身", 20, DhxTheme.PAPER_INK))
	var origins: Array = options.get("origins", [])
	if origins.is_empty():
		parent.add_child(DhxTheme.paper_label("未读取到出身选项，请检查内容数据。", 15, DhxTheme.CINNABAR))
		return
	var list := DhxTheme.vbox(6)
	parent.add_child(list)
	for o in origins:
		var oid := str(o.get("id", ""))
		var row := DhxTheme.row_panel(false)
		list.add_child(row)
		var h := DhxTheme.hbox(10)
		row.add_child(h)
		var info := DhxTheme.vbox(1)
		info.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		h.add_child(info)
		var top := DhxTheme.hbox(10)
		info.add_child(top)
		top.add_child(DhxTheme.label(str(o.get("label", oid)), 18, DhxTheme.PAPER))
		top.add_child(DhxTheme.label("初始铜钱 %d" % int(o.get("copper", 0)), 13, DhxTheme.GOLD))
		var desc := DhxTheme.label(str(o.get("desc", "")), 14, DhxTheme.PAPER_DIM)
		desc.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		info.add_child(desc)
		var btn := DhxTheme.button("选择", "PaperButton")
		btn.custom_minimum_size = Vector2(72.0, 34.0)
		btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		btn.pressed.connect(_select_origin.bind(oid))
		h.add_child(btn)
		_origin_rows[oid] = row
		_origin_buttons[oid] = btn

func _build_root_section(parent: VBoxContainer) -> void:
	parent.add_child(DhxTheme.paper_label("灵根", 20, DhxTheme.PAPER_INK))
	var mode_row := DhxTheme.hbox(8)
	parent.add_child(mode_row)
	for item in [["single", "单灵根"], ["dual", "双灵根"], ["heavenly", "天灵根"]]:
		var mode_id: String = item[0]
		var btn := DhxTheme.button(item[1], "PaperButton")
		btn.custom_minimum_size = Vector2(96.0, 34.0)
		btn.pressed.connect(_set_root_mode.bind(mode_id))
		mode_row.add_child(btn)
		_root_mode_buttons[mode_id] = btn
	mode_row.add_child(DhxTheme.hspacer())
	mode_row.add_child(DhxTheme.paper_label("单灵根/双灵根同元素增伤 10%，天灵根全元素增伤 15%", 13, DhxTheme.PAPER_INK_DIM))

	var elem_row := DhxTheme.hbox(8)
	parent.add_child(elem_row)
	for el in ELEMENTS:
		var btn := DhxTheme.button(ELEMENT_NAMES[el], "PaperButton")
		btn.custom_minimum_size = Vector2(58.0, 36.0)
		btn.tooltip_text = "选择%s元素" % str(ELEMENT_NAMES[el])
		btn.pressed.connect(_toggle_element.bind(el))
		elem_row.add_child(btn)
		_element_buttons[el] = btn
	_root_preview = DhxTheme.paper_label("", 16, DhxTheme.JADE_DARK)
	parent.add_child(_root_preview)

func _build_attr_section(parent: VBoxContainer) -> void:
	var title_row := DhxTheme.hbox(10)
	parent.add_child(title_row)
	title_row.add_child(DhxTheme.paper_label("五属性", 20, DhxTheme.PAPER_INK))
	title_row.add_child(DhxTheme.hspacer())
	_remaining_label = DhxTheme.paper_label("", 16, DhxTheme.JADE_DARK)
	title_row.add_child(_remaining_label)
	var list := DhxTheme.vbox(4)
	parent.add_child(list)
	for key in ATTR_KEYS:
		var row := DhxTheme.hbox(8)
		list.add_child(row)
		var lbl := DhxTheme.paper_label(ATTR_NAMES[key], 17, DhxTheme.PAPER_INK)
		lbl.custom_minimum_size = Vector2(52.0, 0.0)
		row.add_child(lbl)
		var minus_btn := DhxTheme.button("−", "PaperButton")
		minus_btn.custom_minimum_size = Vector2(36.0, 32.0)
		minus_btn.pressed.connect(_change_attr.bind(key, -1))
		row.add_child(minus_btn)
		var val_lbl := DhxTheme.paper_label("50", 19, DhxTheme.PAPER_INK)
		val_lbl.custom_minimum_size = Vector2(42.0, 0.0)
		val_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		row.add_child(val_lbl)
		var plus_btn := DhxTheme.button("＋", "PaperButton")
		plus_btn.custom_minimum_size = Vector2(36.0, 32.0)
		plus_btn.pressed.connect(_change_attr.bind(key, 1))
		row.add_child(plus_btn)
		var bar := ProgressBar.new()
		bar.min_value = float(attr_base)
		bar.max_value = float(attr_base + attr_pool)
		bar.value = float(attr_base)
		bar.custom_minimum_size = Vector2(140.0, 10.0)
		bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		bar.show_percentage = false
		bar.add_theme_stylebox_override("background", DhxTheme.box(Color(0.820, 0.775, 0.670), DhxTheme.BRONZE_DIM, 1, 3, 0.0))
		bar.add_theme_stylebox_override("fill", DhxTheme.bar_fill(DhxTheme.JADE_DARK))
		row.add_child(bar)
		_attr_value_labels[key] = val_lbl
		_attr_plus_buttons[key] = plus_btn
		_attr_minus_buttons[key] = minus_btn
		_attr_bars[key] = bar
	parent.add_child(DhxTheme.paper_label("基础 %d，每项可加至 %d，共可分配 %d 点（总和不超过 %d）" % [attr_base, attr_base + attr_pool, attr_pool, attr_base * 5 + attr_pool], 13, DhxTheme.PAPER_INK_DIM))

# ---------------------------------------------------------------------------
# 交互逻辑
# ---------------------------------------------------------------------------

func _on_name_changed(_new_text: String) -> void:
	_update_name_count()

func _update_name_count() -> void:
	if _name_count == null or _name_edit == null:
		return
	_name_count.text = "%d/%d" % [_name_edit.text.strip_edges().length(), NAME_MAX]

func _change_age(delta: int) -> void:
	_age = clampi(_age + delta, age_min, age_max)
	_refresh_age()

func _refresh_age() -> void:
	if _age_label != null:
		_age_label.text = "%d 岁" % _age

func _select_origin(oid: String) -> void:
	_origin_id = oid
	_refresh_origin()

func _refresh_origin() -> void:
	for oid in _origin_buttons.keys():
		var selected: bool = str(oid) == _origin_id
		var btn: Button = _origin_buttons[oid]
		btn.text = "已选" if selected else "选择"
		btn.theme_type_variation = &"PrimaryButton" if selected else &"PaperButton"
		var row: PanelContainer = _origin_rows[oid]
		if selected:
			row.add_theme_stylebox_override("panel", DhxTheme.box(Color(0.18, 0.26, 0.21, 0.96), DhxTheme.JADE, 2, 4, 8.0))
		else:
			row.add_theme_stylebox_override("panel", DhxTheme.box(DhxTheme.ROW_BG, Color(0.300, 0.260, 0.210, 0.90), 1, 4, 8.0))

func _set_root_mode(mode: String) -> void:
	_root_mode = mode
	match mode:
		"single":
			if _chosen.size() > 1:
				_chosen = [_chosen[0]]
			if _chosen.is_empty():
				_chosen = ["wood"]
		"dual":
			if _chosen.size() > 2:
				_chosen = [_chosen[0], _chosen[1]]
		"heavenly":
			_chosen = []
	_refresh_root()

func _toggle_element(el: String) -> void:
	if _root_mode == "heavenly":
		return
	if _root_mode == "single":
		_chosen = [el]
	else:
		if _chosen.has(el):
			_chosen.erase(el)
		elif _chosen.size() < 2:
			_chosen.append(el)
		else:
			_show_error("双灵根只能选择两个不同元素，请先取消一个。")
			return
	_refresh_root()

func _root_label_text() -> String:
	match _root_mode:
		"single":
			if _chosen.size() == 1:
				return "单灵根 · %s灵根" % str(ELEMENT_NAMES.get(_chosen[0], _chosen[0]))
			return "单灵根 · 请选择一枚元素"
		"dual":
			if _chosen.size() == 2:
				return "双灵根 · %s%s灵根" % [str(ELEMENT_NAMES.get(_chosen[0], _chosen[0])), str(ELEMENT_NAMES.get(_chosen[1], _chosen[1]))]
			return "双灵根 · 请选择两枚不同元素（已选 %d/2）" % _chosen.size()
		_:
			return "天灵根 · 五行皆通（全元素技能伤害 +15%）"

func _refresh_root() -> void:
	for mode_id in _root_mode_buttons.keys():
		var btn: Button = _root_mode_buttons[mode_id]
		btn.theme_type_variation = &"PrimaryButton" if str(mode_id) == _root_mode else &"PaperButton"
	var heavenly: bool = _root_mode == "heavenly"
	for el in _element_buttons.keys():
		var ebtn: Button = _element_buttons[el]
		var is_chosen: bool = _chosen.has(str(el))
		ebtn.disabled = heavenly
		ebtn.theme_type_variation = &"PrimaryButton" if is_chosen else &"PaperButton"
	if _root_preview != null:
		_root_preview.text = _root_label_text()

func _attr_sum() -> int:
	var total := 0
	for key in ATTR_KEYS:
		total += int(_attrs.get(key, attr_base))
	return total

func _remaining_points() -> int:
	return attr_base * 5 + attr_pool - _attr_sum()

func _change_attr(key: String, delta: int) -> void:
	if not _attrs.has(key):
		return
	var cur := int(_attrs[key])
	var nxt := cur + delta
	if delta > 0 and _remaining_points() <= 0:
		_show_error("可分配点数已用完，可点「−」从其他属性取回。")
		return
	if nxt < attr_base or nxt > attr_base + attr_pool:
		return
	_attrs[key] = nxt
	_show_hint()
	_refresh_attrs()

func _refresh_attrs() -> void:
	var remaining := _remaining_points()
	for key in ATTR_KEYS:
		var v := int(_attrs.get(key, attr_base))
		var lbl: Label = _attr_value_labels[key]
		lbl.text = str(v)
		lbl.add_theme_color_override("font_color", DhxTheme.JADE_DARK if v > attr_base else DhxTheme.PAPER_INK)
		var bar: ProgressBar = _attr_bars[key]
		bar.value = float(v)
		var plus: Button = _attr_plus_buttons[key]
		plus.disabled = remaining <= 0 or v >= attr_base + attr_pool
		var minus: Button = _attr_minus_buttons[key]
		minus.disabled = v <= attr_base
	if _remaining_label != null:
		_remaining_label.text = "剩余可分配：%d" % remaining
		_remaining_label.add_theme_color_override("font_color", DhxTheme.CINNABAR if remaining == 0 else DhxTheme.JADE_DARK)

func _refresh_all() -> void:
	_refresh_age()
	_refresh_origin()
	_refresh_root()
	_refresh_attrs()
	_update_name_count()
	if _seed_label != null:
		_seed_label.text = "世界种子 %d" % _seed

func _show_hint() -> void:
	if _error_label != null:
		_error_label.text = "请确认姓名、出身、灵根与属性分配，然后踏入大荒。"
		_error_label.add_theme_color_override("font_color", DhxTheme.PAPER_INK_DIM)

func show_error(msg: String) -> void:
	if _error_label == null:
		return
	_error_label.text = msg
	_error_label.add_theme_color_override("font_color", DhxTheme.CINNABAR if msg != "" else DhxTheme.PAPER_INK_DIM)

func _show_error(msg: String) -> void:
	show_error(msg)

# ---------------------------------------------------------------------------
# 随机开局 / 校验 / 输出
# ---------------------------------------------------------------------------

func randomize_all() -> void:
	var rng := RandomNumberGenerator.new()
	rng.randomize()
	_seed = rng.randi_range(1, 2147483646)
	if _name_edit != null:
		_name_edit.text = NAME_POOL[rng.randi_range(0, NAME_POOL.size() - 1)]
	_age = rng.randi_range(age_min, age_max)
	var origins: Array = options.get("origins", [])
	if not origins.is_empty():
		_origin_id = str(origins[rng.randi_range(0, origins.size() - 1)].get("id", _origin_id))
	var roll := rng.randf()
	if roll < 0.55:
		_root_mode = "single"
		_chosen = [ELEMENTS[rng.randi_range(0, ELEMENTS.size() - 1)]]
	elif roll < 0.90:
		_root_mode = "dual"
		var a := rng.randi_range(0, ELEMENTS.size() - 1)
		var b := rng.randi_range(0, ELEMENTS.size() - 2)
		if b >= a:
			b += 1
		_chosen = [ELEMENTS[a], ELEMENTS[b]]
	else:
		_root_mode = "heavenly"
		_chosen = []
	for key in ATTR_KEYS:
		_attrs[key] = attr_base
	var left := attr_pool
	var guard := 0
	while left > 0 and guard < 1000:
		guard += 1
		var key: String = ATTR_KEYS[rng.randi_range(0, ATTR_KEYS.size() - 1)]
		if int(_attrs[key]) < attr_base + attr_pool:
			_attrs[key] = int(_attrs[key]) + 1
			left -= 1
	_refresh_all()
	_show_hint()

func validate() -> String:
	var n := ""
	if _name_edit != null:
		n = _name_edit.text.strip_edges()
	if n.is_empty():
		return "姓名不能为空"
	if n.length() > NAME_MAX:
		return "姓名不能超过 %d 个字" % NAME_MAX
	for i in n.length():
		if n.unicode_at(i) < 32:
			return "姓名包含非法字符"
	if _age < age_min or _age > age_max:
		return "初始年龄必须在 %d–%d 之间" % [age_min, age_max]
	if _origin_id == "":
		return "请选择出身"
	if _root_mode == "single" and _chosen.size() != 1:
		return "单灵根需要选择一个元素"
	if _root_mode == "dual":
		if _chosen.size() != 2:
			return "双灵根需要选择两个不同元素"
		if _chosen[0] == _chosen[1]:
			return "双灵根的两个元素不能相同"
	var total := 0
	for key in ATTR_KEYS:
		var v := int(_attrs.get(key, attr_base))
		if v < attr_base or v > attr_base + attr_pool:
			return "%s 需在 %d–%d 之间" % [str(ATTR_NAMES[key]), attr_base, attr_base + attr_pool]
		total += v
	if total > attr_base * 5 + attr_pool:
		return "属性总和不能超过 %d" % (attr_base * 5 + attr_pool)
	return ""

func build_profile() -> Dictionary:
	var root := {}
	match _root_mode:
		"single":
			root = {"kind": "single", "element": _chosen[0] if _chosen.size() > 0 else "wood"}
		"dual":
			root = {"kind": "dual", "first": _chosen[0] if _chosen.size() > 0 else "wood", "second": _chosen[1] if _chosen.size() > 1 else "fire"}
		_:
			root = {"kind": "heavenly"}
	var attrs := {}
	for key in ATTR_KEYS:
		attrs[key] = int(_attrs.get(key, attr_base))
	var nm := ""
	if _name_edit != null:
		nm = _name_edit.text.strip_edges()
	return {
		"name": nm,
		"origin": _origin_id,
		"age": _age,
		"spiritual_root": root,
		"attributes": attrs,
	}

func _on_submit() -> void:
	var err := validate()
	if err != "":
		show_error(err)
		return
	show_error("")
	emit_signal("submitted", _seed, build_profile())

func _on_back() -> void:
	emit_signal("back_requested")

# 供外部（测试/主场景）读取或设置
func get_seed() -> int:
	return _seed

func set_name_text(value: String) -> void:
	if _name_edit != null:
		_name_edit.text = value
	_update_name_count()

func select_origin(oid: String) -> void:
	_select_origin(oid)

func set_root(mode: String, elements: Array[String]) -> void:
	_root_mode = mode
	_chosen = elements.duplicate()
	_refresh_root()

func get_attr_values() -> Dictionary:
	return _attrs.duplicate()

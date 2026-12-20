extends Control
## 游戏 HUD：角色状态、日历/地图、悬赏追踪、首领血条、技能栏、交互提示与 toast。

const DhxTheme = preload("res://scripts/theme.gd")
const SkillSlot = preload("res://scripts/skill_slot.gd")

const SKILL_COUNT := 8

var _name_label: Label
var _realm_label: Label
var _sub_label: Label
var _hp_bar: ProgressBar
var _hp_text: Label
var _mp_bar: ProgressBar
var _mp_text: Label
var _shield_row: HBoxContainer
var _shield_bar: ProgressBar
var _shield_text: Label
var _money_label: Label
var _status_label: Label
var _calendar_label: Label
var _map_label: Label
var _combat_label: Label
var _quest_box: VBoxContainer
var _quest_sig := ""
var _boss_panel: PanelContainer
var _boss_name: Label
var _boss_hp_text: Label
var _boss_bar: ProgressBar
var _skill_slots: Array = []
var _prompt_panel: PanelContainer
var _prompt_label: Label
var _toast_box: VBoxContainer
var _toasts: Array = []
var _flash_rect: ColorRect
var _flash := 0.0
var _death_panel: PanelContainer
var _built := false

func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	set_process(true)
	_build()

func _build() -> void:
	if _built:
		return
	_built = true

	# 受击红晕（最底层，不拦截鼠标）
	_flash_rect = ColorRect.new()
	_flash_rect.color = Color(0.68, 0.10, 0.08, 0.0)
	_flash_rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_flash_rect.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(_flash_rect)

	_build_status_panel()
	_build_center_panel()
	_build_quest_panel()
	_build_boss_panel()
	_build_skill_bar()
	_build_prompt()
	_build_death_panel()

	_toast_box = DhxTheme.vbox(6)
	_toast_box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_toast_box.alignment = BoxContainer.ALIGNMENT_BEGIN
	DhxTheme.place_top_center(_toast_box, 168.0, 620.0, 0.0)
	add_child(_toast_box)

	var hint := DhxTheme.label("C 行功   N 观人   I 行囊\nB 道法   M 悬赏   K 存档\nG 互动   Z 调息   Esc 暂停", 13, DhxTheme.PAPER)
	hint.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hint.add_theme_color_override("font_outline_color", Color(0.04, 0.07, 0.06, 0.95))
	hint.add_theme_constant_override("outline_size", 4)
	DhxTheme.place_bottom_left(hint, 18.0, 20.0, 178.0, 66.0)
	add_child(hint)

func _build_status_panel() -> void:
	var panel := DhxTheme.panel("HudPanel")
	panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	DhxTheme.place_top_left(panel, 16.0, 16.0, 340.0, 0.0)
	add_child(panel)
	var box := DhxTheme.vbox(5)
	panel.add_child(box)

	var head := DhxTheme.hbox(8)
	box.add_child(head)
	_name_label = DhxTheme.label("", 20, DhxTheme.GOLD)
	head.add_child(_name_label)
	_realm_label = DhxTheme.label("", 15, DhxTheme.JADE_BRIGHT)
	head.add_child(_realm_label)
	head.add_child(DhxTheme.hspacer())

	_sub_label = DhxTheme.label("", 13, DhxTheme.PAPER_DIM)
	box.add_child(_sub_label)

	var hp_row := DhxTheme.hbox(6)
	box.add_child(hp_row)
	var hp_lbl := DhxTheme.label("气血", 13, DhxTheme.MUTED)
	hp_lbl.custom_minimum_size = Vector2(34.0, 0.0)
	hp_row.add_child(hp_lbl)
	_hp_bar = ProgressBar.new()
	DhxTheme.apply_bar(_hp_bar, DhxTheme.CINNABAR)
	_hp_bar.custom_minimum_size = Vector2(120.0, 16.0)
	_hp_bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_hp_bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_hp_bar.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hp_row.add_child(_hp_bar)
	_hp_text = DhxTheme.label("", 13, DhxTheme.PAPER)
	_hp_text.custom_minimum_size = Vector2(86.0, 0.0)
	_hp_text.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	hp_row.add_child(_hp_text)

	var mp_row := DhxTheme.hbox(6)
	box.add_child(mp_row)
	var mp_lbl := DhxTheme.label("灵力", 13, DhxTheme.MUTED)
	mp_lbl.custom_minimum_size = Vector2(34.0, 0.0)
	mp_row.add_child(mp_lbl)
	_mp_bar = ProgressBar.new()
	DhxTheme.apply_bar(_mp_bar, Color(0.330, 0.600, 0.860))
	_mp_bar.custom_minimum_size = Vector2(120.0, 12.0)
	_mp_bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_mp_bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_mp_bar.mouse_filter = Control.MOUSE_FILTER_IGNORE
	mp_row.add_child(_mp_bar)
	_mp_text = DhxTheme.label("", 13, DhxTheme.PAPER)
	_mp_text.custom_minimum_size = Vector2(86.0, 0.0)
	_mp_text.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	mp_row.add_child(_mp_text)

	_shield_row = DhxTheme.hbox(6)
	box.add_child(_shield_row)
	var sh_lbl := DhxTheme.label("护盾", 13, DhxTheme.MUTED)
	sh_lbl.custom_minimum_size = Vector2(34.0, 0.0)
	_shield_row.add_child(sh_lbl)
	_shield_bar = ProgressBar.new()
	DhxTheme.apply_bar(_shield_bar, Color(0.470, 0.760, 0.980))
	_shield_bar.custom_minimum_size = Vector2(120.0, 10.0)
	_shield_bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_shield_bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_shield_bar.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_shield_row.add_child(_shield_bar)
	_shield_text = DhxTheme.label("", 13, Color(0.70, 0.86, 1.0))
	_shield_text.custom_minimum_size = Vector2(86.0, 0.0)
	_shield_text.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_shield_row.add_child(_shield_text)
	_shield_row.visible = false

	_money_label = DhxTheme.label("", 14, DhxTheme.GOLD)
	box.add_child(_money_label)

	_status_label = DhxTheme.label("", 13, DhxTheme.JADE_BRIGHT)
	_status_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_status_label.visible = false
	box.add_child(_status_label)

func _build_center_panel() -> void:
	var panel := DhxTheme.panel("HudPanel")
	panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	DhxTheme.place_top_center(panel, 12.0, 390.0, 0.0)
	add_child(panel)
	var box := DhxTheme.vbox(2)
	panel.add_child(box)
	_calendar_label = DhxTheme.label("", 16, DhxTheme.PAPER)
	_calendar_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	box.add_child(_calendar_label)
	var row := DhxTheme.hbox(10)
	row.alignment = BoxContainer.ALIGNMENT_CENTER
	box.add_child(row)
	_map_label = DhxTheme.label("", 18, DhxTheme.GOLD)
	row.add_child(_map_label)
	_combat_label = DhxTheme.label("交战中", 14, DhxTheme.CINNABAR)
	_combat_label.visible = false
	row.add_child(_combat_label)

func _build_quest_panel() -> void:
	var panel := DhxTheme.panel("HudPanel")
	panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	DhxTheme.place_top_right(panel, 16.0, 16.0, 310.0, 0.0)
	add_child(panel)
	var box := DhxTheme.vbox(4)
	panel.add_child(box)
	box.add_child(DhxTheme.label("悬赏追踪", 14, DhxTheme.BRONZE))
	_quest_box = DhxTheme.vbox(3)
	box.add_child(_quest_box)
	_quest_box.add_child(DhxTheme.label("尚未接取悬赏", 14, DhxTheme.PAPER_DIM))

func _build_boss_panel() -> void:
	_boss_panel = DhxTheme.panel("HudPanel")
	_boss_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	DhxTheme.place_top_center(_boss_panel, 88.0, 540.0, 0.0)
	_boss_panel.visible = false
	add_child(_boss_panel)
	var box := DhxTheme.vbox(4)
	_boss_panel.add_child(box)
	var head := DhxTheme.hbox(8)
	box.add_child(head)
	_boss_name = DhxTheme.label("", 18, Color(1.0, 0.82, 0.76))
	head.add_child(_boss_name)
	head.add_child(DhxTheme.hspacer())
	_boss_hp_text = DhxTheme.label("", 14, DhxTheme.PAPER_DIM)
	head.add_child(_boss_hp_text)
	_boss_bar = ProgressBar.new()
	DhxTheme.apply_bar(_boss_bar, DhxTheme.CINNABAR)
	_boss_bar.custom_minimum_size = Vector2(0.0, 20.0)
	_boss_bar.mouse_filter = Control.MOUSE_FILTER_IGNORE
	box.add_child(_boss_bar)

func _build_skill_bar() -> void:
	var panel := DhxTheme.panel("HudPanel")
	panel.name = "SkillBar"
	panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	DhxTheme.place_bottom_center(panel, 12.0, 880.0, 0.0)
	add_child(panel)
	var grid := GridContainer.new()
	grid.name = "SkillGrid"
	grid.columns = 8
	grid.mouse_filter = Control.MOUSE_FILTER_IGNORE
	grid.add_theme_constant_override("h_separation", 6)
	grid.add_theme_constant_override("v_separation", 6)
	panel.add_child(grid)
	for i in SKILL_COUNT:
		var slot = SkillSlot.new()
		slot.name = "SkillSlot%d" % i
		slot.mouse_filter = Control.MOUSE_FILTER_IGNORE
		grid.add_child(slot)
		_skill_slots.append(slot)

func _build_prompt() -> void:
	_prompt_panel = DhxTheme.panel("HudPanel")
	_prompt_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	DhxTheme.place_bottom_center(_prompt_panel, 130.0, 440.0, 0.0)
	_prompt_panel.visible = false
	add_child(_prompt_panel)
	_prompt_label = DhxTheme.label("", 17, DhxTheme.PAPER)
	_prompt_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_prompt_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_prompt_panel.add_child(_prompt_label)

func _build_death_panel() -> void:
	_death_panel = DhxTheme.panel("HudPanel")
	_death_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_death_panel.anchor_left = 0.5
	_death_panel.anchor_right = 0.5
	_death_panel.anchor_top = 0.5
	_death_panel.anchor_bottom = 0.5
	_death_panel.offset_left = -280.0
	_death_panel.offset_right = 280.0
	_death_panel.offset_top = -34.0
	_death_panel.offset_bottom = 34.0
	_death_panel.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_death_panel.grow_vertical = Control.GROW_DIRECTION_BOTH
	_death_panel.visible = false
	add_child(_death_panel)
	var lbl := DhxTheme.label("寿元已尽 · 按 K 读档或 Esc 返回菜单", 23, DhxTheme.CINNABAR)
	lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_death_panel.add_child(lbl)

# ---------------------------------------------------------------------------
# 刷新
# ---------------------------------------------------------------------------

func update_view(v: Dictionary) -> void:
	if not _built or v.is_empty():
		return
	var player: Dictionary = v.get("player", {})
	_name_label.text = str(player.get("name", ""))
	_realm_label.text = str(player.get("realm_label", ""))
	_sub_label.text = "%s · %s · %d 岁" % [
		str(player.get("origin_label", "")),
		str(player.get("spiritual_root_label", "")),
		int(player.get("age", 0)),
	]
	var max_hp := maxi(1, int(player.get("max_hp", 1)))
	var hp := clampi(int(player.get("hp", 0)), 0, max_hp)
	_hp_bar.max_value = float(max_hp)
	_hp_bar.value = float(hp)
	_hp_text.text = "%d / %d" % [hp, max_hp]
	var max_mp := maxi(1, int(player.get("max_mp", 1)))
	var mp := clampi(int(player.get("mp", 0)), 0, max_mp)
	_mp_bar.max_value = float(max_mp)
	_mp_bar.value = float(mp)
	_mp_text.text = "%d / %d" % [mp, max_mp]
	var max_shield := int(player.get("max_shield", 0))
	var shield := int(player.get("shield", 0))
	_shield_row.visible = max_shield > 0 or shield > 0
	if _shield_row.visible:
		var ms := maxi(1, max_shield)
		_shield_bar.max_value = float(ms)
		_shield_bar.value = float(clampi(shield, 0, ms))
		_shield_text.text = "%d / %d" % [shield, ms]
	var money := "铜钱 %d　·　功德 %d" % [int(player.get("copper", 0)), int(player.get("karma", 0))]
	var sin_v := int(player.get("sin", 0))
	if sin_v > 0:
		money += "　·　罪业 %d" % sin_v
	_money_label.text = money

	var st_parts := PackedStringArray()
	var statuses: Array = player.get("statuses", [])
	for s in statuses:
		if s is Dictionary:
			var sd: Dictionary = s
			st_parts.append("%s %.1fs" % [str(sd.get("label", sd.get("kind", ""))), float(int(sd.get("remaining_ticks", 0))) / 60.0])
	var cult: Dictionary = player.get("cultivation", {})
	if not cult.is_empty():
		var cpct := float(int(cult.get("progress_bp", 0))) / 100.0
		var txt := ""
		if not bool(cult.get("has_technique", false)):
			txt = "未修习功法（向村长请教或研习秘籍）"
		else:
			txt = "修为 %s %.1f%%·主修《%s》" % [str(cult.get("label", "")), cpct, str(cult.get("technique_name", ""))]
			if bool(cult.get("is_full", false)) and bool(cult.get("needs_breakthrough", false)):
				txt += "·可冲关(C)" if cult.get("can_breakthrough", false) else "·瓶颈(C)"
		st_parts.append(txt)
	if bool(player.get("meditating", false)):
		st_parts.append("打坐中")
	if bool(player.get("defending", false)):
		st_parts.append("格挡中")
	var casting: Variant = player.get("casting", null)
	if casting is Dictionary:
		var cd: Dictionary = casting
		st_parts.append("施展 %s %.1fs" % [str(cd.get("name", "")), float(int(cd.get("remaining_ticks", 0))) / 60.0])
	if bool(player.get("dead", false)):
		st_parts.append("身死")
	_status_label.text = "　".join(st_parts)
	_status_label.visible = not st_parts.is_empty()

	_calendar_label.text = str(v.get("calendar_text", ""))
	_map_label.text = str(v.get("map_name", ""))
	var flags: Dictionary = v.get("flags", {})
	_combat_label.visible = bool(flags.get("in_combat", false))

	_update_quests(v)
	_update_boss(v)
	_update_skills(v, mp)

	var interact: Variant = v.get("interact", null)
	if interact is Dictionary and str((interact as Dictionary).get("prompt", "")) != "":
		_prompt_label.text = str((interact as Dictionary).get("prompt", ""))
		_prompt_panel.visible = true
	else:
		_prompt_panel.visible = false
	_death_panel.visible = bool(player.get("dead", false))

func _update_skills(v: Dictionary, mp: int) -> void:
	var skills: Array = v.get("skills", [])
	for i in _skill_slots.size():
		var slot = _skill_slots[i]
		if i < skills.size() and skills[i] is Dictionary:
			slot.update_from(skills[i], mp)
		else:
			slot.update_from({}, mp)

func _update_quests(v: Dictionary) -> void:
	var quests: Array = v.get("quests", [])
	var flags: Dictionary = v.get("flags", {})
	var near_board := bool(flags.get("near_board", false))
	var sig := str(quests) + "|" + str(near_board)
	if sig == _quest_sig:
		return
	_quest_sig = sig
	for c in _quest_box.get_children():
		_quest_box.remove_child(c)
		c.queue_free()
	if quests.is_empty():
		_quest_box.add_child(DhxTheme.label("暂无悬赏", 14, DhxTheme.PAPER_DIM))
		return
	for q in quests:
		if not (q is Dictionary):
			continue
		var qd: Dictionary = q
		var state := str(qd.get("state", "available"))
		var head := HBoxContainer.new()
		head.add_theme_constant_override("separation", 6)
		head.mouse_filter = Control.MOUSE_FILTER_IGNORE
		var nm := DhxTheme.label(str(qd.get("name", "")), 15, DhxTheme.PAPER)
		nm.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		nm.clip_text = true
		head.add_child(nm)
		head.add_child(DhxTheme.label(DhxTheme.quest_state_label(state), 13, DhxTheme.quest_state_color(state)))
		_quest_box.add_child(head)
		var objectives: Array = qd.get("objectives", [])
		for o in objectives:
			if not (o is Dictionary):
				continue
			var od: Dictionary = o
			var done := bool(od.get("done", false))
			var txt := str(od.get("text", ""))
			var progress := "%d/%d" % [int(od.get("current", 0)), int(od.get("target", 1))]
			var ol := DhxTheme.label("%s　%s" % [txt, progress], 13, DhxTheme.JADE_BRIGHT if done else DhxTheme.PAPER_DIM)
			ol.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			_quest_box.add_child(ol)
		if state == "available":
			var tip := "已到悬赏板前，按 G 打开悬赏" if near_board else "前往石灯渡悬赏板（按 G）接取"
			_quest_box.add_child(DhxTheme.label(tip, 12, DhxTheme.GOLD))
		elif state == "completed":
			_quest_box.add_child(DhxTheme.label("回石灯渡悬赏板领奖（按 G）", 12, Color(0.56, 0.80, 0.98)))

func _update_boss(v: Dictionary) -> void:
	var boss: Dictionary = {}
	var entities: Array = v.get("entities", [])
	for e in entities:
		if e is Dictionary and bool((e as Dictionary).get("is_boss", false)) and int((e as Dictionary).get("hp", 0)) > 0:
			boss = e
			break
	if boss.is_empty():
		_boss_panel.visible = false
		return
	_boss_panel.visible = true
	_boss_name.text = str(boss.get("name", "首领"))
	var mhp := maxi(1, int(boss.get("max_hp", 1)))
	var bhp := clampi(int(boss.get("hp", 0)), 0, mhp)
	_boss_bar.max_value = float(mhp)
	_boss_bar.value = float(bhp)
	_boss_hp_text.text = "%d / %d" % [bhp, mhp]

# ---------------------------------------------------------------------------
# Toast / 受击反馈
# ---------------------------------------------------------------------------

func add_toast(text: String, level: String = "info") -> void:
	if not _built or text == "":
		return
	while _toasts.size() >= 5:
		var old: Dictionary = _toasts.pop_front()
		var old_node: Variant = old.get("node", null)
		if old_node != null and is_instance_valid(old_node):
			var on: Control = old_node
			if on.get_parent() != null:
				on.get_parent().remove_child(on)
			on.queue_free()
	var p := PanelContainer.new()
	p.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var border := DhxTheme.BRONZE
	var bg := Color(0.090, 0.080, 0.068, 0.92)
	var fg := DhxTheme.PAPER
	match level:
		"good":
			border = DhxTheme.JADE
			fg = Color(0.84, 0.97, 0.88)
		"warn":
			border = DhxTheme.CINNABAR
			bg = Color(0.160, 0.075, 0.060, 0.94)
			fg = Color(1.0, 0.86, 0.78)
	p.add_theme_stylebox_override("panel", DhxTheme.box(bg, border, 1, 4, 8.0))
	var l := DhxTheme.label(text, 15, fg)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	l.mouse_filter = Control.MOUSE_FILTER_IGNORE
	p.add_child(l)
	_toast_box.add_child(p)
	_toasts.append({"node": p, "ttl": 3.6})

func flash_damage(amount: int) -> void:
	_flash = clampf(_flash + 0.35 + minf(float(amount) / 80.0, 0.4), 0.0, 1.0)

func toast_count() -> int:
	return _toasts.size()

func _process(delta: float) -> void:
	if _flash > 0.0:
		_flash = maxf(0.0, _flash - delta * 1.8)
		_flash_rect.color = Color(0.68, 0.10, 0.08, _flash * 0.32)
	var i := 0
	while i < _toasts.size():
		var t: Dictionary = _toasts[i]
		t["ttl"] = float(t["ttl"]) - delta
		var node_v: Variant = t.get("node", null)
		if node_v == null or not is_instance_valid(node_v):
			_toasts.remove_at(i)
			continue
		var node: Control = node_v
		var ttl := float(t["ttl"])
		node.modulate = Color(1.0, 1.0, 1.0, clampf(ttl / 0.6, 0.0, 1.0))
		if ttl <= 0.0:
			if node.get_parent() != null:
				node.get_parent().remove_child(node)
			node.queue_free()
			_toasts.remove_at(i)
		else:
			i += 1

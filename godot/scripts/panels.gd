extends Control
## 模态面板：行囊/装备、悬赏、对话、存读档、暂停、结算。
## 所有面板共享同一套卷轴风格；打开时拦截鼠标，关闭后隐藏。
## 面板不直接修改游戏状态：通过信号把意图交给 main.gd（主菜单读档）或 game.gd（游戏内）。

const DhxTheme = preload("res://scripts/theme.gd")

signal closed(kind: String)
signal action_load(slot: int)
signal accept_quest(quest_id: String)
signal claim_quest(quest_id: String)
signal equip_item(instance_id: int)
signal unequip_slot(slot: String)
signal use_item(instance_id: int)
signal save_requested(slot: int)
signal load_requested(slot: int)
signal resume_requested
signal return_to_menu_requested
signal quit_requested
signal meditate_requested(on: bool)
signal retreat_requested(days: int)
signal sect_requested(site: String, action: String)
signal rest_day_requested
signal refine_pill_requested
signal breakthrough_requested
signal talk_requested(npc: String, topic: String)
signal invite_meal_requested(npc: String)
signal learn_technique_requested(item_id: int)
signal set_technique_requested(tech_id: String)
signal start_craft_requested(recipe_id: String)
signal cancel_craft_requested
signal claim_craft_requested

const SLOT_LABEL := {
	"main_weapon": "主武器",
	"offhand": "副手",
	"head": "头部",
	"body": "衣甲",
	"feet": "鞋履",
	"accessory1": "饰品一",
	"accessory2": "饰品二",
}

var session: GameSession
var in_game := false
var _kind := ""
var _box: VBoxContainer
var _msg_label: Label
var _quest_sig := ""
var _inv_sig := ""
var _cult_sig := ""
var _prod_sig := ""
var _journal_id := ""
var _journal_raw := ""
var _journal_tick := 0

func _ready() -> void:
	theme = DhxTheme.make_theme()
	mouse_filter = Control.MOUSE_FILTER_STOP
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	visible = false
	set_process(false)

func setup(p_session: GameSession, p_in_game: bool) -> void:
	session = p_session
	in_game = p_in_game

func is_open() -> bool:
	return _kind != ""

func current_kind() -> String:
	return _kind

# ---------------------------------------------------------------------------
# 基础构建
# ---------------------------------------------------------------------------

func _clear() -> void:
	for c in get_children():
		remove_child(c)
		c.queue_free()
	_box = null
	_msg_label = null

func _reset(kind: String, width: float, paper: bool = false) -> VBoxContainer:
	_clear()
	_kind = kind
	visible = true
	_quest_sig = ""
	_inv_sig = ""
	_prod_sig = ""
	var dim := ColorRect.new()
	dim.color = Color(0.02, 0.02, 0.025, 0.62)
	dim.mouse_filter = Control.MOUSE_FILTER_STOP
	dim.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(dim)
	var center := CenterContainer.new()
	center.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	center.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(center)
	var panel := PanelContainer.new()
	panel.name = "ModalPanel"
	panel.theme_type_variation = &"PaperPanel" if paper else &"HudPanel"
	panel.custom_minimum_size = Vector2(width, 0.0)
	center.add_child(panel)
	var box := DhxTheme.vbox(12)
	panel.add_child(box)
	_box = box
	return box

func _header(box: VBoxContainer, title: String, subtitle: String = "") -> void:
	var t := DhxTheme.label(title, 28, DhxTheme.GOLD)
	t.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	box.add_child(t)
	if subtitle != "":
		var s := DhxTheme.label(subtitle, 14, DhxTheme.MUTED)
		s.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		s.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		box.add_child(s)
	box.add_child(DhxTheme.separator())

func _message_label(box: VBoxContainer) -> void:
	_msg_label = DhxTheme.label("", 15, DhxTheme.CINNABAR)
	_msg_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_msg_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_msg_label.visible = false
	box.add_child(_msg_label)

func _set_message(msg: String, ok: bool) -> void:
	if _msg_label == null or not is_instance_valid(_msg_label):
		return
	_msg_label.text = msg
	_msg_label.add_theme_color_override("font_color", DhxTheme.JADE_BRIGHT if ok else DhxTheme.CINNABAR)
	_msg_label.visible = msg != ""

func _footer(box: VBoxContainer, close_text: String = "关闭 (Esc)") -> HBoxContainer:
	box.add_child(DhxTheme.separator())
	var row := DhxTheme.hbox(10)
	row.alignment = BoxContainer.ALIGNMENT_END
	var spacer := DhxTheme.hspacer()
	row.add_child(spacer)
	var btn := DhxTheme.button(close_text, "PaperButton", 160.0)
	btn.name = "CloseButton"
	btn.pressed.connect(close)
	row.add_child(btn)
	box.add_child(row)
	return row

func close() -> void:
	if _kind == "":
		return
	var k := _kind
	_kind = ""
	visible = false
	_clear()
	closed.emit(k)

func _parse(raw: String) -> Variant:
	return JSON.parse_string(raw)

# ---------------------------------------------------------------------------
# 存读档
# ---------------------------------------------------------------------------

func open_save() -> void:
	if session == null:
		return
	var box := _reset("save", 640.0)
	_header(box, "存读档", "三槽存档 · 每槽保留最近两代 · 最新一代损坏时自动回退上一代")
	var parsed: Variant = _parse(session.list_slots())
	var slots: Array = parsed if parsed is Array else []
	for i in 3:
		var info: Dictionary = {}
		if i < slots.size() and slots[i] is Dictionary:
			info = slots[i]
		_save_slot_row(box, i + 1, info)
	_message_label(box)
	_footer(box)

func _save_slot_row(box: VBoxContainer, slot: int, info: Dictionary) -> void:
	var exists := bool(info.get("exists", false))
	var corrupt := bool(info.get("corrupt", false))
	var row := PanelContainer.new()
	row.theme_type_variation = &"FlatPanel"
	box.add_child(row)
	var h := DhxTheme.hbox(12)
	row.add_child(h)
	var col := DhxTheme.vbox(3)
	col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	h.add_child(col)
	col.add_child(DhxTheme.label("槽位 %d" % slot, 19, DhxTheme.GOLD))
	var summary := "空槽位"
	if corrupt:
		summary = "存档清单损坏（读取将尝试回退上一代）"
	elif exists:
		var m: Dictionary = info.get("manifest", {})
		var s: Dictionary = m.get("summary", {})
		summary = "%s · %s · %s · %s\n功德 %d · 铜钱 %d · 第 %d 代" % [
			str(s.get("player_name", "")),
			str(s.get("realm_label", "")),
			str(s.get("map_name", "")),
			str(s.get("calendar_text", "")),
			int(s.get("karma", 0)),
			int(s.get("copper", 0)),
			int(m.get("generation", 0)),
		]
	var sl := DhxTheme.label(summary, 14, DhxTheme.PAPER_DIM if not corrupt else DhxTheme.CINNABAR)
	sl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	col.add_child(sl)
	var actions := DhxTheme.vbox(6)
	actions.alignment = BoxContainer.ALIGNMENT_CENTER
	h.add_child(actions)
	if in_game:
		var save_btn := DhxTheme.button("保存", "PrimaryButton", 92.0)
		save_btn.name = "SaveSlot%d" % slot
		save_btn.pressed.connect(_on_save_pressed.bind(slot))
		actions.add_child(save_btn)
	var load_btn := DhxTheme.button("读取", "PaperButton", 92.0)
	load_btn.name = "LoadSlot%d" % slot
	load_btn.disabled = not exists or corrupt
	if load_btn.disabled:
		load_btn.tooltip_text = "该槽位为空或已损坏"
	load_btn.pressed.connect(_on_load_pressed.bind(slot))
	actions.add_child(load_btn)

func _on_save_pressed(slot: int) -> void:
	save_requested.emit(slot)

func _on_load_pressed(slot: int) -> void:
	if in_game:
		load_requested.emit(slot)
	else:
		action_load.emit(slot)

func notify_save_result(ok: bool, msg: String) -> void:
	if _kind != "save":
		return
	open_save()
	_set_message(msg, ok)

func notify_load_error(msg: String) -> void:
	if _kind != "save":
		open_save()
	_set_message(msg, false)

# ---------------------------------------------------------------------------
# 行囊与装备
# ---------------------------------------------------------------------------

func open_inventory(view: Dictionary) -> void:
	var box := _reset("inventory", 900.0)
	_header(box, "行囊与装备", "左侧为装备槽，右侧为行囊。点击「装备 / 卸下 / 使用」立即生效。")
	_render_inventory(box, view)
	_footer(box)

func refresh(view: Dictionary) -> void:
	# 鼠标按下期间不重建面板：重建会释放正被按住的按钮，导致 release 丢失、点击无效。
	if Input.is_mouse_button_pressed(MOUSE_BUTTON_LEFT):
		return
	if _kind == "journal":
		var now := int(view.get("tick", 0))
		if now >= _journal_tick:
			_journal_tick = now + 15
			var raw := str(session.get_village())
			if raw != _journal_raw:
				open_journal(_journal_id, raw)
	elif _kind == "quests":
		var sig := str(view.get("quests", [])) + "|" + str(view.get("flags", {}))
		if sig != _quest_sig:
			open_quests(view)
	elif _kind == "cultivate":
		var sig := str(view.get("player", {}).get("cultivation", {}))
		if sig != _cult_sig:
			open_cultivate(view)
	elif _kind == "inventory":
		var sig := str(view.get("inventory", [])) + "|" + str(view.get("equipment", [])) + "|" + str(view.get("player", {}).get("attack", 0))
		if sig != _inv_sig:
			open_inventory(view)
	elif _kind == "production":
		var psig := str(view.get("production", {})) + "|" + str(view.get("player", {}).get("copper", 0))
		if psig != _prod_sig:
			open_production(view)

func _render_inventory(box: VBoxContainer, view: Dictionary) -> void:
	_inv_sig = str(view.get("inventory", [])) + "|" + str(view.get("equipment", [])) + "|" + str(view.get("player", {}).get("attack", 0))
	var cols := DhxTheme.hbox(18)
	cols.name = "InventoryCols"
	box.add_child(cols)

	# 左：装备槽（固定高度视窗内滚动，避免 7 个槽位把下方功法区顶出 720p）
	var left_wrap := Control.new()
	left_wrap.name = "EquipScrollWrap"
	left_wrap.custom_minimum_size = Vector2(360.0, 210.0)
	left_wrap.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	left_wrap.size_flags_vertical = Control.SIZE_EXPAND_FILL
	cols.add_child(left_wrap)
	var left_scroll := ScrollContainer.new()
	left_scroll.name = "EquipScroll"
	left_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	left_wrap.add_child(left_scroll)
	left_scroll.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var left := DhxTheme.vbox(6)
	left.name = "InventoryLeft"
	left.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left_scroll.add_child(left)
	left.add_child(DhxTheme.label("装备槽", 18, DhxTheme.GOLD))
	var equipment: Array = view.get("equipment", [])
	for slot in equipment:
		if not (slot is Dictionary):
			continue
		var sd: Dictionary = slot
		var row := PanelContainer.new()
		row.theme_type_variation = &"FlatPanel"
		left.add_child(row)
		var h := DhxTheme.hbox(8)
		row.add_child(h)
		var item: Variant = sd.get("item", null)
		if item is Dictionary and item != null:
			var name_col := DhxTheme.vbox(2)
			name_col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			h.add_child(name_col)
			name_col.add_child(DhxTheme.label(str(sd.get("label", "")), 13, DhxTheme.MUTED))
			var it: Dictionary = item
			var nm := DhxTheme.label("%s（%s）" % [str(it.get("name", "")), DhxTheme.rarity_label(str(it.get("rarity", "")))], 16, DhxTheme.rarity_color(str(it.get("rarity", ""))))
			nm.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			name_col.add_child(nm)
			var bonus := DhxTheme.fmt_bonuses(it.get("bonuses", {}))
			if bonus != "":
				name_col.add_child(DhxTheme.label(bonus, 13, DhxTheme.JADE_BRIGHT))
			var un := DhxTheme.button("卸下", "PaperButton", 66.0)
			un.pressed.connect(_on_unequip_pressed.bind(str(sd.get("slot", ""))))
			h.add_child(un)
		else:
			var empty_l := DhxTheme.label("%s　·　（空）" % str(sd.get("label", "")), 14, DhxTheme.PAPER_DIM)
			empty_l.size_flags_vertical = Control.SIZE_SHRINK_CENTER
			h.add_child(empty_l)

	# 右：行囊
	var right := DhxTheme.vbox(6)
	right.name = "InventoryRight"
	right.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.add_child(right)
	var inv: Array = view.get("inventory", [])
	right.add_child(DhxTheme.label("行囊（%d / 30）" % inv.size(), 18, DhxTheme.GOLD))
	# ScrollContainer 的最小尺寸会随子项总高增长；放进普通 Control 容器才能把高度钉住，
	# 否则 720p 下行囊条目一多，下方功法按钮会被顶出画面。
	var scroll_wrap := Control.new()
	scroll_wrap.name = "InventoryScrollWrap"
	scroll_wrap.custom_minimum_size = Vector2(470.0, 170.0)
	scroll_wrap.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll_wrap.size_flags_vertical = Control.SIZE_EXPAND_FILL
	right.add_child(scroll_wrap)
	var scroll := ScrollContainer.new()
	scroll.name = "InventoryScroll"
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll_wrap.add_child(scroll)
	scroll.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var list := DhxTheme.vbox(6)
	list.name = "InventoryList"
	list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(list)
	if inv.is_empty():
		list.add_child(DhxTheme.label("行囊空空如也。", 15, DhxTheme.PAPER_DIM))
	for entry in inv:
		if not (entry is Dictionary):
			continue
		_inventory_row(list, entry)

	# 属性摘要
	var p: Dictionary = view.get("player", {})
	var stats := DhxTheme.label("攻击 %d　·　防御 %d　·　气血上限 %d　·　灵力上限 %d　·　暴击 %.1f%%　·　移速 %d" % [
		int(p.get("attack", 0)), int(p.get("defense", 0)), int(p.get("max_hp", 0)), int(p.get("max_mp", 0)),
		float(int(p.get("crit_bp", 0))) / 100.0, int(p.get("move_speed", 0)),
	], 14, DhxTheme.PAPER_DIM)
	stats.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	box.add_child(stats)

	# 下：功法（M4）——两列紧凑卡片：名称/品阶/上限/倍率/条件 + 操作按钮
	var techniques: Array = view.get("player", {}).get("techniques", [])
	if not techniques.is_empty():
		var tech_inv: Array = view.get("inventory", [])
		var owned_manuals: Dictionary = {}
		for entry in tech_inv:
			if not (entry is Dictionary):
				continue
			var ed: Dictionary = entry
			if str(ed.get("kind", "")) == "manual":
				var tid := str(ed.get("teaches", ""))
				if tid != "":
					owned_manuals[tid] = int(ed.get("instance_id", 0))
		box.add_child(DhxTheme.separator())
		box.add_child(DhxTheme.label("功法  ·  主修决定日修为与境界上限，滚动查看各派传承", 15, DhxTheme.GOLD))
		var grid := GridContainer.new()
		grid.columns = 2
		grid.add_theme_constant_override("h_separation", 10)
		grid.add_theme_constant_override("v_separation", 6)
		var tech_scroll := ScrollContainer.new()
		tech_scroll.custom_minimum_size.y = 170
		tech_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
		box.add_child(tech_scroll)
		grid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		tech_scroll.add_child(grid)
		var ordered := techniques.duplicate()
		ordered.sort_custom(func(a: Dictionary,b: Dictionary) -> bool:
			var first_owned := bool(a.get("learned")) or owned_manuals.has(a.get("id"))
			var second_owned := bool(b.get("learned")) or owned_manuals.has(b.get("id"))
			return first_owned and not second_owned)
		for tv in ordered:
			if not (tv is Dictionary):
				continue
			var td: Dictionary = tv
			var row := PanelContainer.new()
			row.theme_type_variation = &"FlatPanel"
			row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			grid.add_child(row)
			var h := DhxTheme.hbox(6)
			row.add_child(h)
			var col := DhxTheme.vbox(0)
			col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			h.add_child(col)
			var title := "《%s》%s" % [str(td.get("name", "")), str(td.get("grade_label", ""))]
			if bool(td.get("active", false)):
				title += " [主修]"
			elif bool(td.get("learned", false)):
				title += " [已习得]"
			col.add_child(DhxTheme.label(title, 14, DhxTheme.JADE_BRIGHT if bool(td.get("active", false)) else DhxTheme.PAPER))
			var meta := "上限%s · ×%.2f · 入门%s" % [str(td.get("max_realm_label", "")), float(int(td.get("rate_multiplier_bp", 10000))) / 10000.0, str(td.get("required_realm_label", ""))]
			if td.get("requires_element", null) != null:
				meta += " · 需%s灵根" % str(td.get("requires_element", ""))
			col.add_child(DhxTheme.label(meta, 11, DhxTheme.MUTED))
			var passive := str(td.get("combat_summary", ""))
			if passive != "":
				var passive_l := DhxTheme.label("战斗：" + passive, 11, DhxTheme.JADE_BRIGHT if bool(td.get("active", false)) else DhxTheme.GOLD)
				passive_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
				passive_l.name = "TechniquePassive_%s" % str(td.get("id", "")).replace(".", "_")
				col.add_child(passive_l)
			if bool(td.get("learned", false)):
				var pts := int(td.get("proficiency", 0))
				var mlabel := str(td.get("mastery_label", "入门"))
				var mnext: Variant = td.get("mastery_next_threshold", null)
				var mtext := "熟练：%s %d/%d" % [mlabel, pts, int(mnext)] if mnext != null else "熟练：%s %d（已满）" % [mlabel, pts]
				mtext += " · 被动×%d%% · 匹配耗蓝-%d" % [int(td.get("mastery_bonus_bp", 10000)) / 100, int(td.get("mastery_cost_discount", 0))]
				var mastery_l := DhxTheme.label(mtext, 11, DhxTheme.JADE_BRIGHT if bool(td.get("active", false)) else DhxTheme.MUTED)
				mastery_l.name = "TechniqueMastery_%s" % str(td.get("id", "")).replace(".", "_")
				col.add_child(mastery_l)
			var tech_id := str(td.get("id", ""))
			if bool(td.get("learned", false)) and not bool(td.get("active", false)):
				var btn := DhxTheme.button("设为主修", "PaperButton", 82.0)
				btn.pressed.connect(_on_set_technique_pressed.bind(tech_id))
				h.add_child(btn)
			elif not bool(td.get("learned", false)):
				if owned_manuals.has(tech_id):
					var lb := DhxTheme.button("研习《%s》" % str(td.get("name", "")), "PrimaryButton", 108.0)
					lb.pressed.connect(_on_learn_pressed.bind(int(owned_manuals[tech_id])))
					h.add_child(lb)
				else:
					var why := "需寻得秘籍"
					if td.get("block_reason", null) != null:
						why = str(td.get("block_reason", ""))
					h.add_child(DhxTheme.label(why, 11, DhxTheme.MUTED))

func _inventory_row(list: VBoxContainer, it: Dictionary) -> void:
	var row := PanelContainer.new()
	row.theme_type_variation = &"FlatPanel"
	list.add_child(row)
	var h := DhxTheme.hbox(8)
	row.add_child(h)
	var col := DhxTheme.vbox(2)
	col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	h.add_child(col)
	var rarity := str(it.get("rarity", "common"))
	var title := str(it.get("name", ""))
	if int(it.get("quantity", 1)) > 1:
		title += " ×%d" % int(it.get("quantity", 1))
	var kind := str(it.get("kind", "material"))
	if bool(it.get("equipped", false)):
		title += "　[已装备]"
	var name_l := DhxTheme.label(title, 16, DhxTheme.rarity_color(rarity))
	name_l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	col.add_child(name_l)
	var sub := "%s · %s" % [DhxTheme.rarity_label(rarity), _kind_label(kind)]
	if it.get("slot_label", null) != null:
		sub += " · %s" % str(it.get("slot_label", ""))
	col.add_child(DhxTheme.label(sub, 12, DhxTheme.MUTED))
	var bonus := DhxTheme.fmt_bonuses(it.get("bonuses", {}))
	if bonus != "":
		col.add_child(DhxTheme.label(bonus, 13, DhxTheme.JADE_BRIGHT))
	var use_text: Variant = it.get("use_text", null)
	if use_text != null and str(use_text) != "":
		col.add_child(DhxTheme.label(str(use_text), 13, DhxTheme.GOLD))
	var desc := str(it.get("desc", ""))
	if desc != "":
		var dl := DhxTheme.label(desc, 12, DhxTheme.PAPER_DIM)
		dl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		col.add_child(dl)
	var id := int(it.get("instance_id", 0))
	if kind == "equipment":
		var btn := DhxTheme.button("装备", "PaperButton", 70.0)
		btn.disabled = bool(it.get("equipped", false))
		btn.pressed.connect(_on_equip_pressed.bind(id))
		h.add_child(btn)
	elif kind == "consumable":
		var btn := DhxTheme.button("使用", "PaperButton", 70.0)
		btn.pressed.connect(_on_use_pressed.bind(id))
		h.add_child(btn)
	elif kind == "manual":
		var btn := DhxTheme.button("研习", "PrimaryButton", 70.0)
		btn.pressed.connect(_on_learn_pressed.bind(id))
		h.add_child(btn)

func _kind_label(kind: String) -> String:
	match kind:
		"equipment":
			return "装备"
		"consumable":
			return "消耗品"
		"manual":
			return "功法秘籍"
		_:
			return "材料"

func _on_equip_pressed(id: int) -> void:
	equip_item.emit(id)

func _on_unequip_pressed(slot: String) -> void:
	unequip_slot.emit(slot)

func _on_use_pressed(id: int) -> void:
	use_item.emit(id)

func _on_learn_pressed(id: int) -> void:
	learn_technique_requested.emit(id)

func _on_set_technique_pressed(tech_id: String) -> void:
	set_technique_requested.emit(tech_id)

func _on_topic_pressed(npc_id: String, topic_id: String) -> void:
	talk_requested.emit(npc_id, topic_id)

# ---------------------------------------------------------------------------
# 悬赏
# ---------------------------------------------------------------------------

func open_quests(view: Dictionary) -> void:
	var box := _reset("quests", 720.0)
	_header(box, "石灯渡悬赏板", "揭榜除妖，领取奖赏。接取与领奖需站在悬赏板前。")
	# 记录构建时的签名：refresh() 只在任务/位置状态真正变化时才重建面板，
	# 否则每 tick 重建会让按钮在 press 与 release 之间被释放，点击失效。
	_quest_sig = str(view.get("quests", [])) + "|" + str(view.get("flags", {}))
	var quests: Array = view.get("quests", [])
	var flags: Dictionary = view.get("flags", {})
	var near_board := bool(flags.get("near_board", false))
	if quests.is_empty():
		box.add_child(DhxTheme.label("悬赏板上空无一物。", 16, DhxTheme.PAPER_DIM))
	for q in quests:
		if not (q is Dictionary):
			continue
		_quest_row(box, q, near_board)
	_message_label(box)
	_footer(box)

func _quest_row(box: VBoxContainer, q: Dictionary, near_board: bool) -> void:
	var state := str(q.get("state", "available"))
	var row := PanelContainer.new()
	row.theme_type_variation = &"FlatPanel"
	box.add_child(row)
	var col := DhxTheme.vbox(6)
	row.add_child(col)
	var head := DhxTheme.hbox(10)
	col.add_child(head)
	var nm := DhxTheme.label(str(q.get("name", "")), 20, DhxTheme.GOLD)
	nm.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(nm)
	head.add_child(DhxTheme.label(DhxTheme.quest_state_label(state), 15, DhxTheme.quest_state_color(state)))
	var desc := DhxTheme.label(str(q.get("desc", "")), 14, DhxTheme.PAPER_DIM)
	desc.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	col.add_child(desc)
	var objectives: Array = q.get("objectives", [])
	for o in objectives:
		if not (o is Dictionary):
			continue
		var od: Dictionary = o
		var done := bool(od.get("done", false))
		var line := "· [%d / %d] %s" % [int(od.get("current", 0)), int(od.get("target", 1)), str(od.get("text", ""))]
		col.add_child(DhxTheme.label(line, 15, DhxTheme.JADE_BRIGHT if done else DhxTheme.PAPER))
	col.add_child(DhxTheme.label("奖励：%s" % str(q.get("reward_text", "无")), 14, DhxTheme.GOLD))
	var qid := str(q.get("id", ""))
	if state == "available" or state == "completed":
		var hint_text := ""
		if not near_board:
			hint_text = "需走到石灯渡悬赏板前才能%s" % ("接取" if state == "available" else "领奖")
		var actions := DhxTheme.hbox(10)
		col.add_child(actions)
		if state == "available":
			var acc := DhxTheme.button("接取悬赏", "PrimaryButton", 130.0)
			acc.disabled = not bool(q.get("can_accept", false))
			acc.pressed.connect(_on_accept_pressed.bind(qid))
			actions.add_child(acc)
		else:
			var cl := DhxTheme.button("领取奖赏", "PrimaryButton", 130.0)
			cl.disabled = not bool(q.get("can_claim", false))
			cl.pressed.connect(_on_claim_pressed.bind(qid))
			actions.add_child(cl)
		if hint_text != "":
			actions.add_child(DhxTheme.label(hint_text, 13, DhxTheme.CINNABAR))
	elif state == "active":
		col.add_child(DhxTheme.label("进行中：前往黑风林，击败黑风狼王。", 14, DhxTheme.JADE_BRIGHT))
	elif state == "claimed":
		col.add_child(DhxTheme.label("已结算。", 14, DhxTheme.MUTED))

func _on_accept_pressed(quest_id: String) -> void:
	accept_quest.emit(quest_id)

func _on_claim_pressed(quest_id: String) -> void:
	claim_quest.emit(quest_id)


# ---------------------------------------------------------------------------
# 修炼（M3）：修为进度、打坐、闭关、冲关
# ---------------------------------------------------------------------------

const RETREAT_OPTIONS := [1, 3, 7]

func open_cultivate(view: Dictionary) -> void:
	var box := _reset("cultivate", 860.0)
	box.add_theme_constant_override("separation", 6)
	_header(box, "行功录", "雾汀谷南岸采药取石，溪心行功翻倍。北岸西访剑宗，东访药谷，中央遗刻藏道卷。")
	_cult_sig = str(view.get("player", {}).get("cultivation", {}))
	_render_cultivate(box, view)
	_message_label(box)
	_footer(box)

func _render_cultivate(box: VBoxContainer, view: Dictionary) -> void:
	var p: Dictionary = view.get("player", {})
	var c: Dictionary = p.get("cultivation", {})
	var top := PanelContainer.new()
	top.theme_type_variation = &"PaperPanel"
	box.add_child(top)
	var tbox := DhxTheme.vbox(6)
	top.add_child(tbox)
	var trow := DhxTheme.hbox(12)
	tbox.add_child(trow)
	var name_l := DhxTheme.paper_label(str(c.get("label", "凡人")), 29, DhxTheme.PAPER_INK)
	name_l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	trow.add_child(name_l)
	var realm_l := DhxTheme.paper_label("寿元 %d / %d 岁" % [int(c.get("age_years", 0)), int(c.get("lifespan_years", 80))], 16, DhxTheme.PAPER_INK_DIM)
	trow.add_child(realm_l)
	var bar := ProgressBar.new()
	bar.min_value = 0.0
	bar.max_value = 10000.0
	bar.value = float(int(c.get("progress_bp", 0)))
	bar.show_percentage = false
	bar.custom_minimum_size = Vector2(0.0, 22.0)
	DhxTheme.apply_bar(bar, DhxTheme.JADE)
	tbox.add_child(bar)
	var pts := int(c.get("points", 0))
	var th := int(c.get("threshold", 0))
	var line := "修为 %d / %d（%.1f%%）　·　环境：%s ×%.2f" % [
		pts / 1000, (th / 1000) if th > 0 else 0, float(int(c.get("progress_bp", 0))) / 100.0,
		str(c.get("env_label", "—")), float(int(c.get("env_bp", 10000))) / 10000.0]
	tbox.add_child(DhxTheme.paper_label(line, 15, DhxTheme.PAPER_INK_DIM))
	var herbs := int(c.get("herb_count", 0))
	var pills := int(c.get("pill_count", 0))
	var stones := int(c.get("breakthrough_material_owned", 0))
	var daily := float(c.get("daily_gain", 0)) / 1000.0
	var tech := str(c.technique_name) if c.get("technique_name") != null else "尚无主修"
	tbox.add_child(DhxTheme.paper_label("主修  %s　　 灵草  %d 株　　 回气丹  %d 枚　　 下品灵石  %d 枚" % [tech, herbs, pills, stones], 16, DhxTheme.JADE_DARK))
	var blocker: Variant = c.get("retreat_block")
	var stopped := blocker != null or bool(c.get("is_full", false))
	var cols := DhxTheme.hbox(12)
	box.add_child(cols)
	var left := DhxTheme.row_panel()
	left.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.add_child(left)
	var herbs_box := DhxTheme.vbox(8)
	left.add_child(herbs_box)
	herbs_box.add_child(DhxTheme.label("草木引气  ·  每日一株灵草", 18, DhxTheme.GOLD))
	herbs_box.add_child(DhxTheme.label("每日可炼化 %.2f 修为，至瓶颈即停。" % daily, 14))
	var buttons := DhxTheme.hbox(6)
	herbs_box.add_child(buttons)
	for d in RETREAT_OPTIONS:
		var b := DhxTheme.button("闭关 %d 日" % d, "PaperButton")
		b.name = "RetreatDays%d" % d
		b.disabled = stopped or herbs < d
		b.pressed.connect(_on_retreat_pressed.bind(d))
		buttons.add_child(b)
	var right := DhxTheme.row_panel()
	right.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.add_child(right)
	var pill_box := DhxTheme.vbox(8)
	right.add_child(pill_box)
	pill_box.add_child(DhxTheme.label("丹药行功  ·  一枚回气丹", 18, DhxTheme.GOLD))
	pill_box.add_child(DhxTheme.label("药铺以两株灵草、十铜开炉。炼化一日得 %.2f 修为。" % (daily * 3.0), 14))
	var pill := DhxTheme.button("炼化回气丹 · 1 日", "PrimaryButton")
	pill.name = "RefinePill"
	pill.disabled = stopped or pills == 0
	pill.pressed.connect(refine_pill_requested.emit)
	pill_box.add_child(pill)
	var hint := "小境界自动精进。只扣实际闭关天数的药材，瓶颈处多余修为不结转。"
	if blocker != null:
		hint = str(blocker)
	elif herbs == 0 and pills == 0 and not stopped:
		hint = "缺少药材。可从村口向北进雾汀谷，靠近灵草按 G 采集。"
	box.add_child(DhxTheme.label(hint, 15, DhxTheme.JADE_BRIGHT))
	var med_row := DhxTheme.hbox(14)
	box.add_child(med_row)
	var med_on := bool(p.get("meditating", false))
	var med_btn := DhxTheme.button("停止打坐 (Z)" if med_on else "打坐调息 (Z)", "PaperButton", 160.0)
	med_btn.pressed.connect(_on_meditate_pressed.bind(not med_on))
	med_row.add_child(med_btn)
	var rest := DhxTheme.button("休整一日","PaperButton")
	rest.name = "RestDay"
	rest.tooltip_text = "安全处度过一天，消耗寿元时间，采集点与门派照常结算，不增修为。"
	rest.pressed.connect(rest_day_requested.emit)
	med_row.add_child(rest)
	med_row.add_child(DhxTheme.label("调息恢复气血和灵力，温养主修熟练度，不增加修为。", 15, DhxTheme.PAPER_DIM))
	box.add_child(DhxTheme.separator())
	var gate := DhxTheme.hbox(12)
	box.add_child(gate)
	var can := bool(c.get("can_breakthrough", false))
	var odds := "%.1f%%" % (float(c.get("breakthrough_chance_bp", 0)) / 100.0) if c.get("needs_breakthrough", false) else "待大境界圆满"
	var info := DhxTheme.label("冲关  ·  %s　　 耗时 %d 日　　需下品灵石 ×1" % [odds, int(c.get("breakthrough_days", 0))], 17, DhxTheme.GOLD)
	info.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	gate.add_child(info)
	var ch_btn := DhxTheme.button("冲关！", "PrimaryButton", 120.0)
	ch_btn.name = "BreakthroughButton"
	ch_btn.disabled = not can
	ch_btn.pressed.connect(_on_breakthrough_pressed)
	gate.add_child(ch_btn)
	var block: Variant = c.get("block_reason")
	var warning := "失败将损失本层所需修为的 %.0f%%、折寿 %d 年并受伤。灵石与时日不退。" % [float(c.get("failure_loss_bp", 0)) / 100.0, int(c.get("failure_years", 0))]
	if block != null and stopped:
		warning = str(block)
	box.add_child(DhxTheme.label(warning, 14, DhxTheme.PAPER_DIM))

func _on_meditate_pressed(on: bool) -> void:
	meditate_requested.emit(on)

func _on_retreat_pressed(days: int) -> void:
	retreat_requested.emit(days)

func _on_breakthrough_pressed() -> void:
	breakthrough_requested.emit()

func notify_cultivation(msg: String, ok: bool) -> void:
	if _kind != "cultivate":
		return
	_set_message(msg, ok)

# ---------------------------------------------------------------------------
# 石灯渡工坊：共享配方面板（炼丹 / 炼器）
# ---------------------------------------------------------------------------

func _recipe_inputs_text(rows: Array) -> String:
	var parts: Array[String] = []
	for raw in rows:
		if raw is Dictionary:
			var it: Dictionary = raw
			parts.append("%s %d/%d" % [str(it.get("name", "")), int(it.get("owned", 0)), int(it.get("qty", 0))])
	return " · ".join(parts)

func _recipe_outputs_text(rows: Array) -> String:
	var parts: Array[String] = []
	for raw in rows:
		if raw is Dictionary:
			var it: Dictionary = raw
			parts.append("%s ×%d" % [str(it.get("name", "")), int(it.get("qty", 0))])
	return " · ".join(parts)

func open_production(view: Dictionary) -> void:
	var box := _reset("production", 780.0)
	_header(box, "石灯渡工坊", "丹炉炼丹、锻炉炼器共用托管规则：开工即扣材料与铜钱，工作期间可取消并全额返还；完工后自动入包，满包则暂存工位待领取。")
	_prod_sig = str(view.get("production", {})) + "|" + str(view.get("player", {}).get("copper", 0))
	var prod: Dictionary = view.get("production", {})
	var p: Dictionary = view.get("player", {})
	var summary := DhxTheme.label("持有铜钱：%d　·　同一时间只能托管一项生产任务" % int(p.get("copper", 0)), 15, DhxTheme.GOLD)
	box.add_child(summary)
	var job_raw: Variant = prod.get("job", null)
	if job_raw is Dictionary:
		var job: Dictionary = job_raw
		var jpanel := PanelContainer.new()
		jpanel.theme_type_variation = &"PaperPanel"
		jpanel.name = "ProductionJobPanel"
		box.add_child(jpanel)
		var jbox := DhxTheme.vbox(5)
		jpanel.add_child(jbox)
		var is_ready := bool(job.get("ready", false))
		var jtitle := DhxTheme.paper_label("当前任务：%s（%s）" % [str(job.get("name", "")), str(job.get("station_label", ""))], 18, DhxTheme.PAPER_INK)
		jbox.add_child(jtitle)
		var bar := ProgressBar.new()
		bar.name = "ProductionProgress"
		bar.min_value = 0.0
		bar.max_value = 10000.0
		bar.value = float(int(job.get("progress_bp", 0)))
		bar.show_percentage = false
		bar.custom_minimum_size = Vector2(0.0, 18.0)
		DhxTheme.apply_bar(bar, DhxTheme.JADE)
		jbox.add_child(bar)
		var remain := int(job.get("remaining_ticks", 0))
		var status_text := ""
		if is_ready:
			status_text = "已完工 · 待领取：%s" % _recipe_outputs_text(job.get("outputs", []))
		else:
			status_text = "炼制中 · 剩余 %.1f 秒（%d tick） · 预计产物：%s" % [float(remain) / 60.0, remain, _recipe_outputs_text(job.get("outputs", []))]
		jbox.add_child(DhxTheme.paper_label(status_text, 14, DhxTheme.JADE_DARK if is_ready else DhxTheme.PAPER_INK_DIM))
		var jrow := DhxTheme.hbox(10)
		jbox.add_child(jrow)
		var at_station := bool(job.get("at_station", false))
		if is_ready:
			if not at_station:
				jrow.add_child(DhxTheme.label("请回到%s旁领取；成品不会丢失。" % str(job.get("station_label", "工位")), 13, DhxTheme.CINNABAR))
			var claim_btn := DhxTheme.button("领取成品", "PrimaryButton", 140.0)
			claim_btn.name = "ClaimCraftButton"
			claim_btn.disabled = not at_station
			claim_btn.pressed.connect(_on_claim_craft_pressed)
			jrow.add_child(claim_btn)
		else:
			jrow.add_child(DhxTheme.label("可离开工位自由活动；取消任务会返还全部托管材料与铜钱。", 13, DhxTheme.PAPER_DIM))
			var cancel_btn := DhxTheme.button("取消并返还", "PaperButton", 150.0)
			cancel_btn.name = "CancelCraftButton"
			cancel_btn.pressed.connect(_on_cancel_craft_pressed)
			jrow.add_child(cancel_btn)
	else:
		box.add_child(DhxTheme.label("当前无生产任务。靠近丹炉或锻炉后可开工。", 14, DhxTheme.MUTED))

	box.add_child(DhxTheme.label("可用配方", 18, DhxTheme.GOLD))
	var rows: Array = prod.get("recipes", [])
	for raw in rows:
		if not (raw is Dictionary):
			continue
		var r: Dictionary = raw
		var rid := str(r.get("id", ""))
		var row := PanelContainer.new()
		row.theme_type_variation = &"PaperPanel"
		row.name = "RecipeRow_%s" % rid.replace(".", "_")
		box.add_child(row)
		var rv := DhxTheme.vbox(3)
		row.add_child(rv)
		var top := DhxTheme.hbox(8)
		rv.add_child(top)
		var title := DhxTheme.paper_label("%s　[%s]" % [str(r.get("name", "")), str(r.get("station_label", ""))], 16, DhxTheme.PAPER_INK)
		title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		top.add_child(title)
		var btn := DhxTheme.button("开工", "PrimaryButton", 112.0)
		btn.name = "CraftButton_%s" % rid.replace(".", "_")
		btn.disabled = not bool(r.get("can_start", false))
		btn.pressed.connect(_on_start_craft_pressed.bind(rid))
		top.add_child(btn)
		var desc := DhxTheme.paper_label(str(r.get("desc", "")), 12, DhxTheme.PAPER_INK_DIM)
		desc.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		rv.add_child(desc)
		var need := "投入：%s　铜钱 %d　·　%d 秒" % [_recipe_inputs_text(r.get("inputs", [])), int(r.get("copper_cost", 0)), int(r.get("duration_ticks", 0)) / 60]
		rv.add_child(DhxTheme.paper_label(need, 13, DhxTheme.PAPER_INK if bool(r.get("has_materials", false)) else DhxTheme.CINNABAR))
		var out := DhxTheme.paper_label("产出：%s" % _recipe_outputs_text(r.get("outputs", [])), 13, DhxTheme.JADE_DARK)
		rv.add_child(out)
		var reason: Variant = r.get("block_reason", null)
		if reason != null and str(reason) != "":
			rv.add_child(DhxTheme.paper_label("暂不可开工：%s" % str(reason), 12, DhxTheme.PAPER_INK_DIM))
	_message_label(box)
	_footer(box)

func _on_start_craft_pressed(recipe_id: String) -> void:
	start_craft_requested.emit(recipe_id)

func _on_cancel_craft_pressed() -> void:
	cancel_craft_requested.emit()

func _on_claim_craft_pressed() -> void:
	claim_craft_requested.emit()

func notify_production(msg: String, ok: bool) -> void:
	if _kind != "production":
		return
	_set_message(msg, ok)

# ---------------------------------------------------------------------------
# NPC 对话（带可谈话题）
# ---------------------------------------------------------------------------

var _npc_id := ""

func open_sect(site: String, confirm: bool = false) -> void:
	var book: Dictionary = JSON.parse_string(str(session.get_sects()))
	var box := _reset("sect", 750.0)
	var member := str(book.get("member", ""))
	if site == "stele.wuting":
		_header(box,"散修遗刻  ·  归墟道卷","“九层困我十二载，换卷方知天地宽。”")
		box.add_child(DhxTheme.label("结丹后，可引三枚下品灵石的灵气拓印天品道卷。不限灵根，可修至化神圆满。",16))
		box.add_child(DhxTheme.label("碑侧另留青玄剑宗昔年论剑的剑痕。炼气后可用五枚下品灵石追摹，无需拜师。",16))
		_sect_button(box,site,"trace_sword","追摹《剑河真解》 · 5 灵石")
		_sect_button(box,site,"inscribe","拓印《归墟道卷》 · 3 灵石")
	else:
		var home := site.begins_with("hall.")
		var branch := site.replace("hall.","sect.")
		var sect_names := {"sect.jianhe":"青玄剑宗","sect.tiangong":"天工阁","sect.bailu":"百草灵谷","sect.wanshou":"万兽山"}
		var leaders := {"sect.jianhe":"陆停云","sect.tiangong":"秦墨白","sect.bailu":"沈青萝","sect.wanshou":"陆青梧"}
		var manuals := {"sect.jianhe":"《剑河真解》  ·  可至结丹圆满，主修攻击 +5","sect.tiangong":"《天工解谱》  ·  可至化神圆满，主修攻击 +4、防御 +4","sect.bailu":"《百露丹经》  ·  可至元婴圆满，主修气血 +80、治疗 +25%","sect.wanshou":"《万兽驯经》  ·  可至元婴圆满，主修气血 +30、防御 +3"}
		var hall: Dictionary = book.halls[branch]
		_header(box,(sect_names[branch] if branch in sect_names else branch) + ("  ·  藏经阁" if home else "  ·  " + leaders.get(branch,"接引弟子")),manuals.get(branch,"传承心法"))
		box.add_child(DhxTheme.label("药库 %d / 24 株     弟子累计行功 %d 日     每%s日收药五株，行功每日耗两株" % [hall.herbs,hall.training_days,"三" if branch in ["sect.jianhe","sect.tiangong"] else "两"],15,DhxTheme.JADE_BRIGHT))
		box.add_child(DhxTheme.label(_recruitment(book.society),16,DhxTheme.GOLD))
		if member == branch:
			var rank := int(book.get("member_rank", 0))
			var rank_label: String = ["外门","内门","真传","长老"][rank]
			box.add_child(DhxTheme.label("%s弟子    门贡 %d    离开后保留所学，门贡与职级清零。" % [rank_label, book.contribution],16))
			var donate_amount: int = [3,6,9,12][rank]
			if int(hall.herbs) + donate_amount > 24:
				box.add_child(DhxTheme.label("药库余量不足一次交药，超出库存部分用于义诊，门贡照计。",15,DhxTheme.GOLD))
			_sect_button(box,site,"donate","交灵草 %d 株 · 获 %d 门贡" % [donate_amount,donate_amount])
			_sect_button(box,site,"study","请授功法 · %d 门贡" % [3,2,1,1][rank])
			if rank < 3:
				_sect_button(box,site,"promote","晋升职级 · 需门贡与境界")
			_sect_button(box,site,"leave","确认离开 · 清空门贡" if confirm else "辞别师门",not confirm)
		else:
			if home or int(book.society.day) % 6 >= 2:
				box.add_child(DhxTheme.label("开山时请前往雾汀谷，北岸四宗皆有接引弟子。",16))
				_footer(box)
				return
			if not confirm and not book.get("member"):
				_sect_button(box,site,"join","拜入外门 · 需炼气境")
			elif book.get("member"):
				box.add_child(DhxTheme.label("已有师承，需先回原分院辞别。",15))
			box.add_child(DhxTheme.label("动手后分院永久敌对。击杀弟子增加 30 业障，秘籍落地，需自行拾取。",15,DhxTheme.GOLD))
			_sect_button(box,site,"attack","确认袭击 · 永久敌对" if confirm else "夺取功法…",not confirm)
	_message_label(box)
	_footer(box)

func _sect_button(box: VBoxContainer, site: String, action: String, title: String, confirm: bool = false) -> void:
	var b := DhxTheme.button(title,"PaperButton")
	b.name = "Sect_" + action
	if confirm:
		b.pressed.connect(open_sect.bind(site,true))
	else:
		b.pressed.connect(sect_requested.emit.bind(site,action))
	box.add_child(b)

## 刷新后继续选中同一人，即使行程改变了距离排序。
func open_journal(selected: String = "", raw: String = "") -> void:
	_journal_raw = raw if raw != "" else str(session.get_village())
	var parsed: Variant = JSON.parse_string(_journal_raw)
	var book: Dictionary = parsed if parsed is Dictionary else {}
	var rows: Array = book.get("residents", [])
	var box := _reset("journal", 840.0)
	var sects: Dictionary = JSON.parse_string(str(session.get_sects()))
	var path := "散修"
	var sect_names := {"sect.jianhe":"青玄剑宗","sect.tiangong":"天工阁","sect.bailu":"百草灵谷","sect.wanshou":"万兽山"}
	if sects.get("member") != null:
		var rank := int(sects.get("member_rank", 0))
		var rank_label: String = ["外门","内门","真传","长老"][rank]
		path = sect_names.get(sects.member,sects.member) + " %s  ·  门贡 %d" % [rank_label, int(sects.contribution)]
	_header(box, "观人札记", path + "　　 每逢整点结算工钱与饭钱，离村后村民仍照常生活。")
	var news := DhxTheme.button("宗门风云　·　"+_recruitment(sects.society),"PaperButton")
	news.name = "Society"
	news.pressed.connect(open_society)
	box.add_child(news)
	if rows.is_empty():
		box.add_child(DhxTheme.label("此处暂无村民。去石灯渡街头或客栈看看吧。" if not book.is_empty() else "未能读取村账，请关闭后重试。", 16))
		for id in ["sect.jianhe","sect.tiangong","sect.bailu","sect.wanshou"]:
			var hall: Dictionary = sects.halls[id]
			var title: String = {"sect.jianhe":"青玄剑宗","sect.tiangong":"天工阁","sect.bailu":"百草灵谷","sect.wanshou":"万兽山"}[id]
			box.add_child(DhxTheme.label("%s　·　药库 %d / 24　·　弟子行功 %d 日　%s" % [title,hall.herbs,hall.training_days,"敌对" if hall.hostile else ""],16,DhxTheme.JADE_BRIGHT))
		_footer(box)
		return
	var totals := DhxTheme.label("谷圃  %d 穗　　 公仓  %d 份　·　已订 %d 份　　 村库  %d 铜" % [int(book.field), int(book.grain), int(book.reserved), int(book.treasury)], 16, DhxTheme.GOLD)
	totals.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	box.add_child(totals)
	var current: Dictionary = rows[0]
	for row: Dictionary in rows:
		if str(row.id) == selected:
			current = row
	_journal_id = str(current.id)
	var cols := DhxTheme.hbox(18)
	box.add_child(cols)
	var list := DhxTheme.vbox(6)
	list.name = "JournalResidents"
	cols.add_child(list)
	for row: Dictionary in rows:
		var active := str(row.id) == _journal_id
		var name_text := str(row.name) + ("  ·  身旁" if row.nearby else "")
		var btn := DhxTheme.button(name_text, "PrimaryButton" if active else "PaperButton", 200.0)
		btn.pressed.connect(open_journal.bind(str(row.id)))
		list.add_child(btn)
	var card := DhxTheme.row_panel(true)
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.add_child(card)
	var detail := DhxTheme.vbox(7)
	card.add_child(detail)
	detail.add_child(DhxTheme.label("%s   ·   %s" % [current.name, current.activity], 20, DhxTheme.GOLD))
	detail.add_child(DhxTheme.label("饥饿  %d / 100　　 钱袋  %d 铜　　 好感  %+d" % [int(current.hunger), int(current.copper), int(current.favor)], 16))
	detail.add_child(DhxTheme.separator())
	detail.add_child(DhxTheme.label("打算  ·  " + str(current.intention), 17, DhxTheme.JADE_BRIGHT))
	var reason := DhxTheme.label(str(current.reason), 15)
	reason.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	detail.add_child(reason)
	detail.add_child(DhxTheme.label("近期收支", 15, DhxTheme.GOLD))
	var recent: Array = current.recent
	var history := DhxTheme.label("尚无收支记录" if recent.is_empty() else "\n".join(recent), 14, DhxTheme.PAPER_DIM)
	history.name = "JournalHistory"
	history.custom_minimum_size.y = 132
	detail.add_child(history)
	var actions := DhxTheme.hbox(12)
	detail.add_child(actions)
	var invite := DhxTheme.button("请吃饭 · %d 铜" % int(book.price), "PrimaryButton", 156.0)
	invite.name = "InviteMeal"
	invite.disabled = current.invite_block != null
	invite.pressed.connect(invite_meal_requested.emit.bind(_journal_id))
	actions.add_child(invite)
	actions.add_child(DhxTheme.label(str(current.invite_block) if invite.disabled else "公仓扣 1 份粮，好感 +5", 14, DhxTheme.PAPER_DIM))
	_footer(box, "合上札记 (N)")

func open_npc(npc: Dictionary) -> void:
	var box := _reset("npc", 640.0)
	_header(box, str(npc.get("name", "村民")), str(npc.get("activity", "")))
	_npc_id = str(npc.get("def_id", ""))
	var greeting := str(npc.get("greeting", ""))
	if greeting != "":
		var body := DhxTheme.label(greeting, 17, DhxTheme.PAPER)
		body.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		box.add_child(body)
	box.add_child(DhxTheme.separator())
	var resp := DhxTheme.label("", 16, DhxTheme.JADE_BRIGHT)
	resp.name = "DialogueResponse"
	resp.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	resp.visible = false
	box.add_child(resp)
	var topics: Array = npc.get("topics", [])
	if topics.is_empty():
		box.add_child(DhxTheme.label("（这位村民没有更多可谈的话。）", 14, DhxTheme.MUTED))
	else:
		box.add_child(DhxTheme.label("可谈的话题", 15, DhxTheme.GOLD))
		for tp in topics:
			if not (tp is Dictionary):
				continue
			var td: Dictionary = tp
			var row := DhxTheme.hbox(8)
			box.add_child(row)
			var b := DhxTheme.button(str(td.get("label", "")), "PaperButton")
			b.disabled = not bool(td.get("available", true))
			b.pressed.connect(_on_topic_pressed.bind(_npc_id, str(td.get("id", ""))))
			row.add_child(b)
			var hint := ""
			if td.get("hint", null) != null:
				hint = str(td.get("hint", ""))
			elif bool(td.get("done", false)):
				hint = "已谈过"
			if hint != "":
				row.add_child(DhxTheme.label(hint, 13, DhxTheme.MUTED))
	var journal := DhxTheme.button("观人札记 · 请客 (N)", "PaperButton")
	journal.name = "OpenJournal"
	journal.pressed.connect(open_journal.bind(_npc_id))
	box.add_child(journal)
	_message_label(box)
	_footer(box)

func notify_dialogue(text: String) -> void:
	if _kind != "npc":
		return
	var node := find_child("DialogueResponse", true, false)
	if node != null and node is Label:
		var l: Label = node
		l.text = text
		l.visible = text != ""

# ---------------------------------------------------------------------------
# 对话
# ---------------------------------------------------------------------------

func open_dialogue(title: String, text: String) -> void:
	var box := _reset("dialogue", 560.0)
	_header(box, title)
	var body := DhxTheme.label(text, 17, DhxTheme.PAPER)
	body.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	box.add_child(body)
	_footer(box)

# ---------------------------------------------------------------------------
# 道法图鉴（M2：八式神通 + 五行连携规则）
# ---------------------------------------------------------------------------

func _codex_text(text: String, color: Color, size: int = 13) -> Label:
	var l := DhxTheme.label(text, size, color)
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	l.custom_minimum_size = Vector2(320.0, 0.0)
	return l

func _codex_skill_card(s: Dictionary) -> PanelContainer:
	var card := PanelContainer.new()
	card.theme_type_variation = &"FlatPanel"
	card.custom_minimum_size = Vector2(292.0, 0.0)
	var col := DhxTheme.vbox(2)
	card.add_child(col)
	var head := DhxTheme.hbox(6)
	col.add_child(head)
	var el := str(s.get("element", ""))
	var el_col := DhxTheme.element_color(el) if el != "" else DhxTheme.MUTED
	var badge := DhxTheme.label(DhxTheme.element_label(el), 13, el_col.lightened(0.18))
	badge.custom_minimum_size = Vector2(18.0, 0.0)
	head.add_child(badge)
	var nm := DhxTheme.label(str(s.get("name", "")), 15, DhxTheme.PAPER)
	nm.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	nm.clip_text = true
	head.add_child(nm)
	head.add_child(DhxTheme.label(str(s.get("hotkey", "")), 13, DhxTheme.GOLD))
	var desc := DhxTheme.label(str(s.get("desc", "")), 12, DhxTheme.PAPER_DIM)
	desc.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	desc.custom_minimum_size = Vector2(264.0, 0.0)
	col.add_child(desc)
	var meta := "灵力 %d · 冷却 %.1f 秒" % [int(s.get("mana_cost", 0)), float(int(s.get("cooldown_ticks", 0))) / 60.0]
	col.add_child(DhxTheme.label(meta, 11, DhxTheme.MUTED))
	return card

func open_codex(view: Dictionary) -> void:
	var box := _reset("codex", 1040.0)
	_header(box, "道法图鉴 · 五行连携", "先以元素命中留下灵印，再以相生或相克之法衔接；同元素只刷新灵印，连携后灵印消耗。")
	var cols := DhxTheme.hbox(18)
	box.add_child(cols)
	var left := DhxTheme.vbox(6)
	left.custom_minimum_size = Vector2(600.0, 0.0)
	cols.add_child(left)
	var skills: Array = view.get("skills", [])
	left.add_child(DhxTheme.label("神通 · %d 式" % skills.size(), 18, DhxTheme.GOLD))
	var grid := GridContainer.new()
	grid.name = "CodexSkillGrid"
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 8)
	grid.add_theme_constant_override("v_separation", 6)
	left.add_child(grid)
	for s in skills:
		if s is Dictionary:
			grid.add_child(_codex_skill_card(s))
	var right := DhxTheme.vbox(6)
	right.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.add_child(right)
	right.add_child(DhxTheme.label("五行相生", 18, DhxTheme.GOLD))
	right.add_child(_codex_text("木 → 火 → 土 → 金 → 水 → 木\n旧灵印生新法：额外伤害 ×1.20，并返还灵力 +5。", DhxTheme.JADE_BRIGHT))
	right.add_child(DhxTheme.label("五行相克", 18, DhxTheme.GOLD))
	right.add_child(_codex_text("木克土 · 土克水 · 水克火 · 火克金 · 金克木\n新法克旧灵印：额外伤害 ×1.15；打断非首领前摇并令其失衡 0.8 秒（首领免疫打断）。", Color(0.98, 0.68, 0.42)))
	right.add_child(DhxTheme.label("实战连携", 18, DhxTheme.GOLD))
	right.add_child(_codex_text("· 青元剑气(木) → 赤炎火球(火)\n  木生火·共鸣：爆发回灵，适合持久对耗。\n· 青元剑气(木) → 庚金剑气(金)\n  金克木·破招：打断敌招，适合抢攻。\n· 庚金剑气(金) → 玄水寒潮(水)\n  金生水·共鸣：远程消耗并迟滞敌人。\n· 赤炎火球(火) → 玄水寒潮(水)\n  水克火·破招：先灼烧后控场。\n· 回春诀(木/X) 回复气血并驱散异常；\n  灵盾术(土/R) 受土灵根亲和加成。\n· 妖敌：北侧赤焰妖狐(火)惧寒潮；\n  南侧玄铁残傀(金)惧火法；功法被动随主修生效。", DhxTheme.PAPER))
	_footer(box)

# ---------------------------------------------------------------------------
# 暂停
# ---------------------------------------------------------------------------

func open_pause() -> void:
	var box := _reset("pause", 420.0)
	_header(box, "暂停", "世界已冻结，模拟停止推进。")
	var col := DhxTheme.vbox(10)
	box.add_child(col)
	var resume := DhxTheme.button("继续游戏", "PrimaryButton")
	resume.name = "ResumeButton"
	resume.custom_minimum_size = Vector2(0.0, 42.0)
	resume.pressed.connect(func() -> void: resume_requested.emit())
	col.add_child(resume)
	var save := DhxTheme.button("存读档", "PaperButton")
	save.custom_minimum_size = Vector2(0.0, 40.0)
	save.pressed.connect(open_save)
	col.add_child(save)
	var menu := DhxTheme.button("返回主菜单", "PaperButton")
	menu.custom_minimum_size = Vector2(0.0, 40.0)
	menu.pressed.connect(func() -> void: return_to_menu_requested.emit())
	col.add_child(menu)
	var quit := DhxTheme.button("退出游戏", "PaperButton")
	quit.custom_minimum_size = Vector2(0.0, 40.0)
	quit.pressed.connect(func() -> void: quit_requested.emit())
	col.add_child(quit)

# ---------------------------------------------------------------------------
# 结算
# ---------------------------------------------------------------------------

func open_settlement(title: String, lines: Array) -> void:
	var box := _reset("settlement", 520.0)
	_header(box, title, "悬赏完成，因果已记账。")
	for line in lines:
		var l := DhxTheme.label(str(line), 17, DhxTheme.PAPER)
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		box.add_child(l)
	_footer(box, "继续")


func _recruitment(s: Dictionary) -> String:
	var phase := int(s.day) % 6
	if phase < 2:
		return "开山收徒中　·　含今日还有 %d 天　·　每六日开山两天" % (2-phase)
	return "山门停招　·　%d 天后再开　·　届时前往雾汀谷拜师" % (6-phase)

func open_society(history: bool = false) -> void:
	var book: Dictionary = JSON.parse_string(str(session.get_sects()))
	var s: Dictionary = book.society
	var assignments: Dictionary = s.get("assignments", {})
	var box := _reset("society",860)
	var sect_names: Dictionary = _society_sect_names()
	var realms := {"mortal":"凡人","qi_refining":"炼气","foundation":"筑基","golden_core":"结丹","nascent_soul":"元婴"}
	var stages := {"early":"前期","middle":"中期","late":"后期","peak":"圆满"}
	var manuals := {"tech.yinqi":"引气诀","tech.jianhe":"剑河真解","tech.bailu":"百露丹经","tech.guixu":"归墟道卷","tech.tiangong":"天工解谱","tech.wanshou":"万兽驯经"}
	_header(box,"宗门风云　·　第 %d 日" % (int(s.day)+1),_recruitment(s))
	var war_days: int = int(s.get("war_days", 0))
	var relations: int = int(s.get("relations", 0))
	var truce_days: int = int(s.get("truce_days", 0))
	var status: String = "交战中，%d 天后决胜" % war_days if war_days > 0 else "争端 %d / 12" % int(s.get("tension", 0))
	box.add_child(DhxTheme.label("雾汀灵脉　%s　　%s　　历战 %d 场" % [sect_names.get(str(s.vein),"无主"),status,s.wars],18,DhxTheme.GOLD))
	var diplomacy_text: String = "外交　双盟关系 %d（-100～100）　｜　" % relations
	if war_days > 0:
		diplomacy_text += "交战中，%d 天后决胜" % war_days
	elif s.get("talks_due", false):
		diplomacy_text += "停战期满，明日议盟"
	else:
		diplomacy_text += "停战剩余 %d 天" % maxi(0, truce_days)
	var diplomacy: Label = DhxTheme.label(diplomacy_text, 15, DhxTheme.GOLD if war_days > 0 else DhxTheme.JADE_BRIGHT)
	diplomacy.name = "SocietyDiplomacy"
	box.add_child(diplomacy)
	var living_by_sect := {}
	for p in s.people.values():
		if p.died == null and p.sect != null:
			var home := str(p.sect)
			living_by_sect[home] = int(living_by_sect.get(home, 0)) + 1
	var vein_owner := str(s.vein) if s.vein != null else ""
	var alliance_map: Dictionary = s.get("alliances", {})
	var alliance_a_sites: Array[String] = []
	var alliance_b_sites: Array[String] = []
	for site_key in sect_names:
		var site: String = str(site_key)
		if _society_alliance_id(site, alliance_map) == 0:
			alliance_a_sites.append(site)
		else:
			alliance_b_sites.append(site)
	var alliance_rows: Array = [
		{"name": "甲盟", "node": "SocietyAllianceA", "sites": alliance_a_sites},
		{"name": "乙盟", "node": "SocietyAllianceB", "sites": alliance_b_sites},
	]
	for alliance_value in alliance_rows:
		var alliance: Dictionary = alliance_value
		var alliance_line: String = ""
		var members: Array = alliance["sites"]
		for site_value in members:
			var site: String = str(site_value)
			var hall: Dictionary = book.halls.get(site, {})
			if alliance_line != "":
				alliance_line += "　｜　"
			alliance_line += "%s：存活门人 %d　灵草 %d / 24" % [sect_names[site], int(living_by_sect.get(site, 0)), int(hall.get("herbs", 0))]
			if vein_owner == site:
				alliance_line += "　◆占据灵脉"
		if alliance_line == "":
			alliance_line = "暂无宗门"
		var summary: Label = DhxTheme.label("同盟：%s　%s" % [str(alliance["name"]), alliance_line], 15, DhxTheme.JADE_BRIGHT)
		summary.name = str(alliance["node"])
		summary.tooltip_text = "缺药会加剧争端"
		summary.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		box.add_child(summary)
	var actions := DhxTheme.hbox(10)
	actions.name = "SocietyActions"
	var flip := DhxTheme.button("查看修士名册" if history else "查看大事记 · 最近二十四条","PaperButton")
	flip.name = "FlipSociety"
	flip.pressed.connect(open_society.bind(not history))
	actions.add_child(flip)
	var diplomacy_button := DhxTheme.button("宗门往来","PaperButton")
	diplomacy_button.name = "OpenDiplomacy"
	diplomacy_button.pressed.connect(open_diplomacy)
	actions.add_child(diplomacy_button)
	box.add_child(actions)
	# ScrollContainer 的最小高度会随名册行数增长；用定高容器把滚动区与 860×700 预算隔离。
	var scroll_wrap := Control.new()
	scroll_wrap.name = "SocietyScrollWrap"
	scroll_wrap.custom_minimum_size = Vector2(0.0, 230.0)
	scroll_wrap.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	box.add_child(scroll_wrap)
	var scroll := ScrollContainer.new()
	scroll.name = "SocietyScroll"
	scroll_wrap.add_child(scroll)
	scroll.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var list := DhxTheme.vbox(7)
	list.name = "SocietyRows"
	scroll.add_child(list)
	if history:
		if s.news.is_empty():
			list.add_child(DhxTheme.label("今日风平浪静。跨日后在此查看师承、突破与战报。",16))
		for i in range(s.news.size()-1,-1,-1):
			list.add_child(DhxTheme.label(str(s.news[i]),16))
	else:
		var cell_widths: Array[float] = [84.0, 62.0, 112.0, 96.0, 96.0, 96.0]
		for person_key in s.people:
			var p: Dictionary = s.people[person_key]
			var stage: String = str(p.stage.kind)
			var rank: String = str(realms.get(p.realm,p.realm)) + ("%d层" % p.stage.layer if stage == "qi" else str(stages.get(stage,"")))
			var cause: String = str({"age":"寿尽","war":"战殁"}.get(p.get("death_cause",""),"故去"))
			var state: String = "第%d日%s" % [int(p.died)+1,cause] if p.died != null else str(sect_names.get(str(p.sect),"散修"))
			if p.died == null and p.sect == null and p.get("home_map") != null:
				state = "迁居中"
			var person_id: String = str(p.get("id", str(person_key)))
			var action: String = ""
			var action_value: Variant = assignments.get(person_id)
			if action_value != null:
				action = str(action_value).strip_edges()
			if action == "":
				action_value = assignments.get(str(person_key))
				if action_value != null:
					action = str(action_value).strip_edges()
			if action == "":
				action = "—"
			var row := DhxTheme.hbox(8)
			list.add_child(row)
			var cells: Array[String] = [str(p.name),"%d 岁" % int(float(p.age_days)/360),state,rank,str(manuals.get(str(p.manual),"未得功法")),"修为 %d" % p.progress]
			for i in range(cells.size()):
				var label: Label = DhxTheme.label(cells[i],16,DhxTheme.MUTED if p.died != null else DhxTheme.JADE_BRIGHT)
				label.custom_minimum_size.x = cell_widths[i]
				row.add_child(label)
			var action_label: Label = DhxTheme.label(action,16,DhxTheme.MUTED if p.died != null else DhxTheme.JADE_BRIGHT)
			action_label.custom_minimum_size.x = 150.0
			action_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			action_label.clip_text = true
			action_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
			action_label.mouse_filter = Control.MOUSE_FILTER_PASS
			action_label.tooltip_text = action
			row.add_child(action_label)
	_footer(box)

func _society_sect_names() -> Dictionary:
	return {"sect.jianhe":"青玄剑宗","sect.tiangong":"天工阁","sect.bailu":"百草灵谷","sect.wanshou":"万兽山"}

func _society_alliance_id(site: String, alliances: Dictionary) -> int:
	var original := 1 if site in ["sect.bailu", "sect.wanshou"] else 0
	return int(alliances.get(site, original))

func _society_affinity_key(first: String, second: String) -> String:
	return first + "|" + second if first < second else second + "|" + first

# 两条等长刻度共用中点。左侧为交恶，右侧为交好，数字保留精确值。
func _affinity_row(first: String, second: String, allies: bool, score: int) -> HBoxContainer:
	var row := DhxTheme.hbox(12)
	var names := DhxTheme.label("%s　与　%s" % [first,second],16)
	names.custom_minimum_size.x = 230
	row.add_child(names)
	var relation := DhxTheme.label("同盟" if allies else "跨盟",16,DhxTheme.GOLD if allies else DhxTheme.MUTED)
	row.add_child(relation)
	var scale := DhxTheme.hbox(2)
	scale.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var cold := DhxTheme.CINNABAR.lightened(0.22)
	for sign_value in [-1, 1]:
		var bar := ProgressBar.new()
		bar.custom_minimum_size.y = 9
		bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		bar.fill_mode = ProgressBar.FILL_END_TO_BEGIN if sign_value < 0 else ProgressBar.FILL_BEGIN_TO_END
		bar.value = maxi(0, score * int(sign_value))
		DhxTheme.apply_bar(bar, cold if sign_value < 0 else DhxTheme.JADE)
		scale.add_child(bar)
	row.add_child(scale)
	var tint := DhxTheme.JADE_BRIGHT if score > 0 else (cold if score < 0 else DhxTheme.MUTED)
	var value := DhxTheme.label("%+d" % score if score != 0 else "0",16,tint)
	value.custom_minimum_size.x = 58
	value.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	row.add_child(value)
	return row

func open_diplomacy() -> void:
	var book: Dictionary = JSON.parse_string(str(session.get_sects()))
	var s: Dictionary = book.society
	var sect_names: Dictionary = _society_sect_names()
	var alliance_map: Dictionary = s.get("alliances", {})
	var affinity: Dictionary = s.get("affinity", {})
	var envoy_targets: Dictionary = s.get("envoy_targets", {})
	var box := _reset("society",860)
	var status := "停战期满次日，四宗会商议盟约。"
	if s.get("talks_due", false):
		status = "停战已满，明日四宗将商议盟约。"
	elif int(s.get("war_days", 0)) > 0:
		status = "战事未平，各宗暂缓遣使与议盟。"
	_header(box,"宗门往来　·　第 %d 日" % (int(s.day)+1),status)
	var scroll_wrap := Control.new()
	scroll_wrap.name = "DiplomacyScrollWrap"
	scroll_wrap.custom_minimum_size = Vector2(0.0, 360.0)
	scroll_wrap.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	box.add_child(scroll_wrap)
	var scroll := ScrollContainer.new()
	scroll.name = "DiplomacyScroll"
	scroll_wrap.add_child(scroll)
	scroll.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var content := DhxTheme.vbox(10)
	content.name = "DiplomacyContent"
	content.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(content)
	content.add_child(DhxTheme.label("四宗好感　　交恶 −100　／　中立 0　／　交好 +100",17,DhxTheme.GOLD))
	var affinity_rows := DhxTheme.vbox(6)
	affinity_rows.name = "AffinityRows"
	affinity_rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	content.add_child(affinity_rows)
	var sites: Array = sect_names.keys()
	for i in range(sites.size()):
		for j in range(i + 1, sites.size()):
			var first: String = str(sites[i])
			var second: String = str(sites[j])
			var score := int(affinity.get(_society_affinity_key(first, second),0))
			var allies := _society_alliance_id(first, alliance_map) == _society_alliance_id(second, alliance_map)
			affinity_rows.add_child(_affinity_row(sect_names[first],sect_names[second],allies,score))
	content.add_child(DhxTheme.separator())
	content.add_child(DhxTheme.label("当日使者",18,DhxTheme.GOLD))
	var envoy_rows := DhxTheme.vbox(6)
	envoy_rows.name = "EnvoyRows"
	envoy_rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	content.add_child(envoy_rows)
	if envoy_targets.is_empty():
		var empty_label: Label = DhxTheme.label("今日暂无使者出使。",16,DhxTheme.MUTED)
		envoy_rows.add_child(empty_label)
	else:
		for id in envoy_targets:
			var person: Dictionary = s.people[id]
			var journey := "%s　　%s　→　%s" % [person.name, sect_names[person.sect], sect_names[envoy_targets[id]]]
			envoy_rows.add_child(DhxTheme.label(journey,16,DhxTheme.JADE_BRIGHT))
	var back_row := _footer(box)
	var back := DhxTheme.button("返回名册","PaperButton",160.0)
	back.name = "ReturnSociety"
	back.pressed.connect(open_society.bind(false))
	back_row.add_child(back)
	back_row.move_child(back,0)

extends Control
## 游戏主屏：世界渲染 + HUD + 面板 + 输入采集 + 模拟驱动。
## 权威逻辑全部在 Rust（dhx-sim）；本脚本只负责把输入翻译为命令、把视图与事件翻译为画面。

signal return_to_menu_requested

const DhxTheme = preload("res://scripts/theme.gd")
const WorldView = preload("res://scripts/world_view.gd")
const Hud = preload("res://scripts/hud.gd")
const Panels = preload("res://scripts/panels.gd")

const SKILL_BASIC := "skill.attack.basic"
const SKILL_Q := "skill.sword.qingyuan"
const SKILL_E := "skill.fire.fireball"
const SKILL_R := "skill.support.spirit_shield"
const SKILL_F := "skill.movement.dun"

const SUB_PER_PX := 1000.0 / 32.0
const AIM_RESEND := 0.08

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
var view: Dictionary = {}
var map_data: Dictionary = {}
var paused := false

var _world: Variant
var _hud: Variant
var _panels: Variant

var _last_sent_move := Vector2i(2, 2)
var _defending := false
var _meditating := false
var _last_aim := Vector2.ZERO
var _aim_timer := 0.0
var _last_revision := -1
var _last_map := ""
var _settlement_opened := false
var _retreating := false
## 最近一次鼠标位置（来自 InputEventMouseMotion.position），瞄准与准星都基于它，
## 不依赖 Viewport 缓存的鼠标位置，输入事件注入与真实鼠标行为一致。
var _mouse_pos := Vector2(640.0, 360.0)
## 最近 20 条来自模拟的 error 事件（诊断用，E2E 会读取）。
var error_log: Array[String] = []

func setup(p_session: GameSession, initial_view: Dictionary) -> void:
	session = p_session
	view = initial_view

func _ready() -> void:
	theme = DhxTheme.make_theme()
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)

	_world = WorldView.new()
	_world.name = "WorldView"
	add_child(_world)

	_hud = Hud.new()
	_hud.name = "Hud"
	add_child(_hud)

	_panels = Panels.new()
	_panels.name = "Panels"
	add_child(_panels)
	_panels.setup(session, true)
	_connect_panels()

	_mouse_pos = get_viewport_rect().size * 0.5
	_load_map()
	_apply_view(view, true)
	set_process(true)

# ---------------------------------------------------------------------------
# 对外查询（供 UI 冒烟测试与 main.gd 使用）
# ---------------------------------------------------------------------------

func get_world() -> Variant:
	return _world

func get_hud() -> Variant:
	return _hud

func get_panels() -> Variant:
	return _panels

func is_paused() -> bool:
	return paused

func current_view() -> Dictionary:
	return view

func show_toast(text: String, level: String = "info") -> void:
	if _hud != null:
		_hud.add_toast(text, level)

# ---------------------------------------------------------------------------
# 面板信号
# ---------------------------------------------------------------------------

func _connect_panels() -> void:
	_panels.closed.connect(_on_panel_closed)
	_panels.save_requested.connect(_on_save_requested)
	_panels.load_requested.connect(_on_load_requested)
	_panels.accept_quest.connect(_on_accept_quest)
	_panels.claim_quest.connect(_on_claim_quest)
	_panels.equip_item.connect(_on_equip_item)
	_panels.unequip_slot.connect(_on_unequip_slot)
	_panels.use_item.connect(_on_use_item)
	_panels.meditate_requested.connect(_on_meditate_pressed)
	_panels.retreat_requested.connect(_on_retreat_pressed)
	_panels.breakthrough_requested.connect(_on_breakthrough_pressed)
	_panels.resume_requested.connect(_on_resume_requested)
	_panels.return_to_menu_requested.connect(_on_return_to_menu)
	_panels.quit_requested.connect(_on_quit)

func _on_panel_closed(kind: String) -> void:
	if kind == "pause":
		paused = false
	_last_sent_move = Vector2i(2, 2)
	_aim_timer = AIM_RESEND

func _on_resume_requested() -> void:
	paused = false
	_panels.close()

func _on_return_to_menu() -> void:
	paused = false
	_panels.close()
	return_to_menu_requested.emit()

func _on_quit() -> void:
	get_tree().quit(0)

func _on_save_requested(slot: int) -> void:
	var res: Dictionary = _parse_dict(session.request_save(slot))
	if bool(res.get("ok", false)):
		_panels.notify_save_result(true, "已保存到槽位 %d（第 %d 代）" % [int(res.get("slot", slot)), int(res.get("generation", 0))])
	else:
		_panels.notify_save_result(false, "保存失败：%s" % _err_message(res))

func _on_load_requested(slot: int) -> void:
	var res: Dictionary = _parse_dict(session.load_game(slot))
	if not bool(res.get("ok", false)):
		_panels.notify_load_error("读取失败：%s" % _err_message(res))
		return
	paused = false
	view = res.get("view", {})
	_last_revision = -1
	_last_map = ""
	_settlement_opened = false
	_load_map()
	_panels.close()
	_apply_view(view, true)
	_world.reset_transients()
	if bool(res.get("used_fallback", false)):
		show_toast("最新一代存档损坏，已自动回退到上一代存档。", "warn")
	else:
		show_toast("已读取槽位 %d 的存档。" % slot, "good")

func _on_meditate_pressed(on: bool) -> void:
	_meditating = on
	_submit({"type": "meditate", "on": on})
	_after_panel_action("已开始打坐。" if on else "已停止打坐。")

func _on_retreat_pressed(days: int) -> void:
	_retreating = true
	_submit({"type": "advance_world", "days": days})
	_after_panel_action("闭关 %d 日……" % days)
	_retreating = false

func _on_breakthrough_pressed() -> void:
	_submit({"type": "breakthrough"})
	_after_panel_action("冲关……")

## 面板操作后立即推进若干帧并刷新视图，使面板内状态（如修为进度、冲关结果）即时可见。
func _after_panel_action(_msg: String) -> void:
	for i in 3:
		if not paused:
			session.step(1.0 / 60.0)
	_pump()
	if _panels.is_open() and _panels.current_kind() == "cultivate":
		_panels.open_cultivate(view)

func _on_accept_quest(quest_id: String) -> void:
	_submit({"type": "accept_quest", "quest": quest_id})

func _on_claim_quest(quest_id: String) -> void:
	_submit({"type": "claim_quest", "quest": quest_id})

func _on_equip_item(instance_id: int) -> void:
	_submit({"type": "equip", "item": instance_id})

func _on_unequip_slot(slot: String) -> void:
	_submit({"type": "unequip", "slot": slot})

func _on_use_item(instance_id: int) -> void:
	_submit({"type": "use_item", "item": instance_id})

# ---------------------------------------------------------------------------
# 每帧驱动
# ---------------------------------------------------------------------------

func _process(delta: float) -> void:
	if session == null or not session.is_loaded():
		return
	if paused:
		return
	if _panels.is_open():
		_suppress_world_input()
	else:
		_handle_held_input(delta)
	session.step(delta)
	_pump()

func _suppress_world_input() -> void:
	if _last_sent_move != Vector2i.ZERO:
		_submit({"type": "move", "dx": 0, "dy": 0})
		_last_sent_move = Vector2i.ZERO
	if _defending:
		_defending = false
		_submit({"type": "defend", "on": false})
	if bool(view.get("player", {}).get("meditating", false)):
		_submit({"type": "meditate", "on": false})

func _handle_held_input(delta: float) -> void:
	# 1) 移动（按住语义，仅在变化时发送）
	var dx := int(Input.is_action_pressed("dhx_move_right")) - int(Input.is_action_pressed("dhx_move_left"))
	var dy := int(Input.is_action_pressed("dhx_move_down")) - int(Input.is_action_pressed("dhx_move_up"))
	var dir := Vector2i(dx, dy)
	if dir != _last_sent_move:
		_last_sent_move = dir
		_submit({"type": "move", "dx": dx, "dy": dy})
		if dx != 0 or dy != 0:
			_meditating = false

	# 2) 格挡（按住右键）
	var defend_now := Input.is_action_pressed("dhx_defend")
	if defend_now != _defending:
		_defending = defend_now
		_submit({"type": "defend", "on": defend_now})
		if defend_now:
			_meditating = false

	# 3) 瞄准（鼠标世界坐标 → 玩家指向向量）
	var mouse_local := _mouse_pos
	var mouse_world_px: Vector2 = _world.screen_to_world_px(mouse_local)
	_world.set_mouse_world(mouse_world_px, true)
	var player_px := _px_of(view.get("player", {}).get("pos", {}))
	var aim_px := mouse_world_px - player_px
	_aim_timer += delta
	if aim_px.length() >= 4.0:
		var aim_n := aim_px.normalized()
		if _last_aim == Vector2.ZERO or _last_aim.dot(aim_n) < 0.995 or _aim_timer >= AIM_RESEND:
			_last_aim = aim_n
			_aim_timer = 0.0
			var aim_sub := aim_px * SUB_PER_PX
			_submit({"type": "aim", "dx": int(aim_sub.x), "dy": int(aim_sub.y)})

# ---------------------------------------------------------------------------
# 输入事件
# ---------------------------------------------------------------------------

func _input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		_mouse_pos = (event as InputEventMouseMotion).position

func _unhandled_input(event: InputEvent) -> void:
	if session == null or not session.is_loaded():
		return
	if event is InputEventKey:
		var ke: InputEventKey = event
		if not ke.pressed or ke.echo:
			return
		match ke.keycode:
			KEY_ESCAPE:
				_handle_escape()
			KEY_I:
				_toggle_panel("inventory")
			KEY_M:
				_toggle_panel("quests")
			KEY_K:
				_toggle_panel("save")
			KEY_C:
				_toggle_panel("cultivate")
			KEY_Z:
				_toggle_meditate()
			KEY_G:
				if _world_input_allowed():
					_submit({"type": "interact"})
			KEY_Q:
				_cast_skill(SKILL_Q)
			KEY_E:
				_cast_skill(SKILL_E)
			KEY_R:
				_cast_skill(SKILL_R)
			KEY_F, KEY_SPACE:
				_cast_skill(SKILL_F)
			_:
				return
		get_viewport().set_input_as_handled()
	elif event is InputEventMouseButton:
		var mb: InputEventMouseButton = event
		if mb.pressed and mb.button_index == MOUSE_BUTTON_LEFT:
			if _world_input_allowed():
				_cast_skill(SKILL_BASIC)

func _world_input_allowed() -> bool:
	return not paused and not _panels.is_open()

func _handle_escape() -> void:
	if _panels.is_open():
		if _panels.current_kind() == "pause":
			_on_resume_requested()
		else:
			_panels.close()
		return
	_open_pause()

func _open_pause() -> void:
	paused = true
	_suppress_world_input()
	_panels.open_pause()

func _toggle_panel(kind: String) -> void:
	if paused:
		return
	if _panels.is_open():
		if _panels.current_kind() == kind:
			_panels.close()
			return
		if _panels.current_kind() == "pause":
			return
	_suppress_world_input()
	match kind:
		"inventory":
			_panels.open_inventory(view)
		"quests":
			_panels.open_quests(view)
		"save":
			_panels.open_save()
		"cultivate":
			_panels.open_cultivate(view)

func _toggle_meditate() -> void:
	if not _world_input_allowed():
		return
	_meditating = not bool(view.get("player", {}).get("meditating", false))
	_submit({"type": "meditate", "on": _meditating})

func _cast_skill(skill_id: String) -> void:
	if not _world_input_allowed():
		return
	if bool(view.get("player", {}).get("dead", false)):
		return
	_submit({"type": "cast", "skill": skill_id})

# ---------------------------------------------------------------------------
# 模拟推进与视图/事件处理
# ---------------------------------------------------------------------------

func _submit(cmd: Dictionary) -> void:
	if session == null or not session.is_loaded():
		return
	var res: Dictionary = _parse_dict(session.enqueue_command(JSON.stringify(cmd)))
	if not bool(res.get("ok", false)):
		show_toast(_err_message(res), "warn")

func _load_map() -> void:
	var m: Dictionary = _parse_dict(session.get_map())
	if m.is_empty():
		return
	map_data = m
	_world.set_map(map_data)
	_last_map = str(m.get("id", ""))

func _pump() -> void:
	var v: Dictionary = _parse_dict(session.get_view())
	if v.is_empty():
		return
	if str(v.get("map", "")) != _last_map:
		_load_map()
		_world.reset_transients()
	_apply_view(v)
	var raw: Variant = JSON.parse_string(session.drain_events(64))
	if raw is Array:
		for ev in raw:
			if ev is Dictionary:
				_handle_event(ev)

func _apply_view(v: Dictionary, force: bool = false) -> void:
	view = v
	_world.update_view(view)
	_hud.update_view(view)
	var rev := int(v.get("revision", 0))
	if force or rev != _last_revision:
		_last_revision = rev
		_panels.refresh(view)

func _handle_event(ev: Dictionary) -> void:
	var kind := str(ev.get("kind", ""))
	match kind:
		"damage":
			_ev_damage(ev)
		"heal":
			var amt := int(ev.get("amount", 0))
			if amt > 0:
				_world.add_floater(_px_of(view.get("player", {}).get("pos", {})), "+%d" % amt, Color(0.55, 0.92, 0.62), false)
		"shield_broken":
			show_toast("护盾破碎！", "warn")
			_world.add_warn_ping(_px_of(view.get("player", {}).get("pos", {})), 28.0, "circle")
		"death":
			var nm := str(ev.get("name", ""))
			if bool(ev.get("is_boss", false)):
				show_toast("首领伏诛：%s" % nm, "good")
			else:
				show_toast("击败 %s" % nm, "good")
		"loot_dropped":
			show_toast("掉落：%s ×%d" % [str(ev.get("name", "")), int(ev.get("quantity", 1))], "info")
		"copper_gained":
			show_toast("获得铜钱 ×%d" % int(ev.get("amount", 0)), "info")
		"item_picked":
			show_toast("拾取：%s ×%d" % [str(ev.get("name", "")), int(ev.get("quantity", 1))], "info")
		"item_equipped":
			var slot := str(ev.get("slot", ""))
			show_toast("装备：%s（%s）" % [str(ev.get("name", "")), str(SLOT_LABEL.get(slot, slot))], "info")
		"item_unequipped":
			var slot2 := str(ev.get("slot", ""))
			show_toast("卸下：%s" % str(SLOT_LABEL.get(slot2, slot2)), "info")
		"item_used":
			show_toast("使用：%s" % str(ev.get("name", "")), "info")
		"boss_phase":
			show_toast("黑风狼王狂暴了！注意蓄力扑击与震地预警。", "warn")
		"telegraph":
			_ev_telegraph(ev)
		"quest_accepted":
			show_toast("接取悬赏：%s" % str(ev.get("name", "")), "good")
		"quest_completed":
			show_toast("悬赏目标完成：%s。返回石灯渡悬赏板领奖。" % str(ev.get("name", "")), "good")
		"quest_claimed":
			_ev_quest_claimed(ev)
		"karma_gained":
			show_toast("功德 +%d（%s）" % [int(ev.get("amount", 0)), str(ev.get("reason", ""))], "good")
		"sin_gained":
			show_toast("业障 +%d（%s）" % [int(ev.get("amount", 0)), str(ev.get("reason", ""))], "warn")
		"interacted":
			_ev_interacted(ev)
		"map_changed":
			_world.reset_transients()
		"player_died":
			show_toast("你重伤昏迷，被村民抬回了石灯渡。", "warn")
		"player_respawned":
			_world.reset_transients()
		"realm_advanced":
			show_toast("境界精进：%s → %s" % [str(ev.get("from", "")), str(ev.get("to", ""))], "good")
		"breakthrough_failed":
			show_toast("冲关失败：损失修为 %d 点、寿元 %d 年" % [int(ev.get("points_lost", 0)) / 1000, int(ev.get("lifespan_lost_years", 0))], "warn")
		"retreat_finished":
			var done := int(ev.get("days_done", 0))
			var asked := int(ev.get("days_requested", 0))
			var why := str(ev.get("reason", ""))
			if _retreating:
				# 面板动作内已由模拟 toast 提示，避免重复。
				pass
			elif why == "breakthrough_ready":
				show_toast("闭关 %d 日：修为圆满，可冲关！" % done, "good")
			elif why == "lifespan":
				show_toast("闭关 %d 日：寿元已尽。" % done, "warn")
			else:
				show_toast("闭关 %d / %d 日结束。" % [done, asked], "info")
		"lifespan_warning":
			show_toast("寿元将尽：仅余 %d 年，速寻突破之法！" % int(ev.get("remaining_years", 0)), "warn")
		"toast":
			show_toast(str(ev.get("text", "")), str(ev.get("level", "info")))
		"error":
			_ev_error(ev)
		_:
			pass

func _ev_damage(ev: Dictionary) -> void:
	var target := int(ev.get("target", 0))
	var amount := int(ev.get("amount", 0))
	var absorbed := int(ev.get("absorbed", 0))
	var crit := bool(ev.get("crit", false))
	if target == 1:
		var ppx := _px_of(view.get("player", {}).get("pos", {}))
		if amount > 0:
			_world.add_floater(ppx, "-%d" % amount, Color(0.95, 0.36, 0.28), true)
			_hud.flash_damage(amount)
		if absorbed > 0:
			_world.add_floater(ppx + Vector2(0.0, -14.0), "盾 -%d" % absorbed, Color(0.55, 0.80, 0.95), false)
	else:
		var epos := _entity_pos_px(target)
		if amount > 0:
			if crit:
				_world.add_floater(epos, "暴击 -%d" % amount, Color(1.0, 0.62, 0.25), true)
			else:
				_world.add_floater(epos, "-%d" % amount, Color(0.96, 0.88, 0.62), false)
			_world.flash_entity(target)

func _ev_telegraph(ev: Dictionary) -> void:
	var shape := str(ev.get("shape", "circle"))
	var pos_px := _px_of(ev.get("pos", {}))
	var radius_px := float(int(ev.get("radius", 0))) / SUB_PER_PX
	if shape == "explosion":
		_world.add_explosion(pos_px, radius_px)
	else:
		_world.add_warn_ping(pos_px, radius_px, shape)

func _ev_quest_claimed(ev: Dictionary) -> void:
	var name := str(ev.get("name", ""))
	var reward := str(ev.get("reward", ""))
	var p: Dictionary = view.get("player", {})
	_settlement_opened = true
	_panels.open_settlement("悬赏结算", [
		"悬赏：%s" % name,
		"奖励：%s" % reward,
		"当前功德：%d" % int(p.get("karma", 0)),
		"当前铜钱：%d" % int(p.get("copper", 0)),
		"行囊中的装备可在「行囊（I）」中穿戴。",
	])

func _ev_interacted(ev: Dictionary) -> void:
	var target_kind := str(ev.get("target_kind", ""))
	if target_kind == "bounty_board":
		_suppress_world_input()
		_panels.open_quests(view)
	elif target_kind == "npc":
		var title := _entity_name(str(ev.get("target", "")), "对话")
		_suppress_world_input()
		_panels.open_dialogue(title, str(ev.get("text", "……")))

func _ev_error(ev: Dictionary) -> void:
	var code := str(ev.get("code", ""))
	var msg := str(ev.get("message", ""))
	error_log.append("%s: %s" % [code, msg])
	if error_log.size() > 20:
		error_log.pop_front()
	if code == "on_cooldown" or code == "busy":
		return
	if _panels.is_open() and _panels.current_kind() == "cultivate":
		_panels.notify_cultivation(msg, false)
	show_toast(msg, "warn")

func _ev_error_debug() -> String:
	return str(error_log)


# ---------------------------------------------------------------------------
# 坐标与查找
# ---------------------------------------------------------------------------

func _px_of(p: Variant) -> Vector2:
	if p is Dictionary:
		var d: Dictionary = p
		return Vector2(float(d.get("x", 0)), float(d.get("y", 0))) / SUB_PER_PX
	return Vector2.ZERO

func _entity_pos_px(entity_id: int) -> Vector2:
	var entities: Array = view.get("entities", [])
	for e in entities:
		if e is Dictionary and int((e as Dictionary).get("id", -1)) == entity_id:
			return _px_of((e as Dictionary).get("pos", {}))
	return _px_of(view.get("player", {}).get("pos", {}))

func _entity_name(def_id: String, fallback: String) -> String:
	var entities: Array = view.get("entities", [])
	for e in entities:
		if e is Dictionary:
			var ed: Dictionary = e
			if str(ed.get("def_id", "")) == def_id:
				return str(ed.get("name", fallback))
	return fallback

func _parse_dict(raw: String) -> Dictionary:
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		return parsed
	return {}

func _err_message(res: Dictionary) -> String:
	var err: Variant = res.get("error", {})
	if err is Dictionary:
		var msg := str((err as Dictionary).get("message", ""))
		if msg != "":
			return msg
	return "未知错误"

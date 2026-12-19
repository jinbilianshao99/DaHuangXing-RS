extends SceneTree
## 实机 GUI 端到端验收（窗口模式，真实输入事件经 Input.parse_input_event 注入）：
## 主菜单 → 建角 → 石灯渡走到悬赏板按 G 接榜 → 过桥进黑风林 →
## 真实 WASD/鼠标瞄准/Q E R F/LMB 战斗并击败黑风狼王 → 拾取穿戴 → 返回领奖 →
## K 面板保存到槽位 1 → Esc 暂停返回主菜单 → 读取存档恢复。
## 全程截取画面到 artifacts/screenshots/，退出码 0/1。

const SUB_PER_PX := 1000.0 / 32.0
const SKILL_BASIC := "skill.attack.basic"
const SKILL_Q := "skill.sword.qingyuan"
const SKILL_E := "skill.fire.fireball"
const SKILL_R := "skill.support.spirit_shield"
const SKILL_F := "skill.movement.dun"

var failures := 0
var main: Node
var game = null
var _down: Dictionary = {}
var _last_mouse := Vector2.ZERO
var _shots_dir := ""
var _verbose := false
var _fight_frames := 0
var _shots: Array[String] = []

func check(cond: bool, msg: String) -> void:
	if cond:
		print("  PASS: ", msg)
	else:
		failures += 1
		print("  FAIL: ", msg)

func _initialize() -> void:
	print("== dhx e2e (windowed, real input events) ==")
	print("  window size=", DisplayServer.window_get_size(), " final_transform=", root.get_final_transform())
	_shots_dir = ProjectSettings.globalize_path("res://").path_join("../artifacts/screenshots").simplify_path()
	DirAccess.make_dir_recursive_absolute(_shots_dir)
	_run()

# ---------------------------------------------------------------------------
# 基础：帧、截图、输入注入
# ---------------------------------------------------------------------------

func _frames(n: int) -> void:
	for i in n:
		await process_frame

func _shot(name: String) -> void:
	await process_frame
	await RenderingServer.frame_post_draw
	var img := root.get_texture().get_image()
	var path := _shots_dir.path_join(name + ".png")
	var err := img.save_png(path)
	if err == OK:
		_shots.append(name + ".png")
		print("  SHOT ", name, ".png ", img.get_size())
	else:
		print("  SHOT FAILED ", name, " err=", err)

func _key_event(code: int, down: bool) -> void:
	var ev := InputEventKey.new()
	ev.keycode = code as Key
	ev.physical_keycode = code as Key
	ev.pressed = down
	Input.parse_input_event(ev)

func _tap_key(code: int) -> void:
	_key_event(code, true)
	await process_frame
	_key_event(code, false)
	await process_frame

func _set_key(code: int, down: bool) -> void:
	if bool(_down.get(code, false)) == down:
		return
	_down[code] = down
	_key_event(code, down)

func _release_keys() -> void:
	for code in [KEY_W, KEY_A, KEY_S, KEY_D]:
		_set_key(code, false)

func _type_text(text: String) -> void:
	for ch in text:
		var u := ch.unicode_at(0)
		var ev := InputEventKey.new()
		ev.unicode = u
		ev.pressed = true
		Input.parse_input_event(ev)
		await process_frame
		var ev2 := InputEventKey.new()
		ev2.unicode = u
		ev2.pressed = false
		Input.parse_input_event(ev2)
		await process_frame

## 画布坐标 → 窗口像素坐标（canvas_items 拉伸下窗口尺寸可能不等于 1280×720）。
func _to_window(canvas_pos: Vector2) -> Vector2:
	return root.get_final_transform() * canvas_pos

func _mouse_move(canvas_pos: Vector2) -> void:
	var pos := _to_window(canvas_pos)
	var ev := InputEventMouseMotion.new()
	ev.position = pos
	ev.global_position = pos
	ev.relative = pos - _last_mouse
	_last_mouse = pos
	Input.parse_input_event(ev)

func _click_at(canvas_pos: Vector2) -> void:
	_mouse_move(canvas_pos)
	await process_frame
	var pos := _to_window(canvas_pos)
	var down := InputEventMouseButton.new()
	down.button_index = MOUSE_BUTTON_LEFT
	down.pressed = true
	down.position = pos
	down.global_position = pos
	Input.parse_input_event(down)
	await process_frame
	var up := InputEventMouseButton.new()
	up.button_index = MOUSE_BUTTON_LEFT
	up.pressed = false
	up.position = pos
	up.global_position = pos
	Input.parse_input_event(up)
	await process_frame

func _collect_buttons(node: Node, text: String, out: Array) -> void:
	if node is Button:
		var b: Button = node
		if b.text == text and b.is_visible_in_tree():
			out.append(b)
	for c in node.get_children():
		_collect_buttons(c, text, out)

func _find_button(text: String, nth: int = 0) -> Button:
	var found: Array = []
	_collect_buttons(main, text, found)
	if nth < found.size():
		return found[nth] as Button
	return null

func _find_label(node: Node, text: String) -> Label:
	if node is Label and (node as Label).text == text and (node as Label).is_visible_in_tree():
		return node as Label
	for c in node.get_children():
		var r := _find_label(c, text)
		if r != null:
			return r
	return null

## 在包含指定文案标签的同一行里找按钮（出身/灵根等行内按钮）。
func _find_button_near_label(label_text: String, button_text: String) -> Button:
	var lbl := _find_label(main, label_text)
	if lbl == null:
		return null
	var n: Node = lbl
	for depth in 8:
		if n == null:
			break
		var found: Array = []
		_collect_buttons(n, button_text, found)
		if found.size() == 1:
			return found[0] as Button
		n = n.get_parent()
	return null

func _click_near_label(label_text: String, button_text: String) -> bool:
	var b := _find_button_near_label(label_text, button_text)
	if b == null:
		print("  !! button near label not found: ", label_text, " / ", button_text)
		return false
	await _click_at(b.get_global_rect().get_center())
	await process_frame
	return true

func _enabled_buttons(text: String) -> Array:
	var all: Array = []
	_collect_buttons(main, text, all)
	var out: Array = []
	for b in all:
		if not (b as Button).disabled:
			out.append(b)
	return out

func _click_button(text: String, nth: int = 0) -> bool:
	var b := _find_button(text, nth)
	if b == null:
		print("  !! button not found: ", text, " #", nth)
		return false
	var center := b.get_global_rect().get_center()
	await _click_at(center)
	await process_frame
	return true

## 点击按钮并等待条件成立；若点击被面板重建吞掉则重试并打印诊断。
func _click_button_until(text: String, cond: Callable, tries: int = 4, nth: int = 0) -> bool:
	for attempt in tries:
		var b := _find_button(text, nth)
		if b == null:
			print("  !! button not found: ", text)
			await _frames(2)
			continue
		if b.disabled:
			print("  !! button disabled: ", text)
			return false
		var rect := b.get_global_rect()
		await _click_at(rect.get_center())
		await _frames(6)
		if bool(cond.call()):
			return true
		var dbg_err: Array = []
		if game != null and is_instance_valid(game):
			dbg_err = game.error_log
		var pv: Dictionary = _view().get("player", {})
		var cv: Dictionary = pv.get("cultivation", {})
		print("  .. retry click '", text, "' #", attempt, " rect=", rect, " kind=", _panel_kind(), " quest=", _quest_state(), " can=", cv.get("can_breakthrough", null), " full=", cv.get("is_full", null), " label=", cv.get("label", ""), " casting=", str(pv.get("casting", null)), " errors=", str(dbg_err))
	return false

func _msg_visible_ok() -> bool:
	var pn: Variant = _panel()
	if pn == null:
		return false
	var lbl: Variant = pn._msg_label
	return lbl != null and is_instance_valid(lbl) and lbl.visible and lbl.text.contains("已保存")

func _parse(raw: String) -> Variant:
	return JSON.parse_string(raw)

func _view() -> Dictionary:
	if game == null or not is_instance_valid(game):
		return {}
	return game.current_view()

func _player_px() -> Vector2:
	var p: Dictionary = _view().get("player", {})
	var pos: Dictionary = p.get("pos", {})
	return Vector2(float(pos.get("x", 0)), float(pos.get("y", 0))) / SUB_PER_PX

func _tile_px(tile: Vector2i) -> Vector2:
	return Vector2(float(tile.x) * 32.0 + 16.0, float(tile.y) * 32.0 + 16.0)

func _panel() -> Variant:
	if game == null or not is_instance_valid(game):
		return null
	return game.get_panels()

func _panel_open() -> bool:
	var pn: Variant = _panel()
	return pn != null and pn.is_open()

func _panel_kind() -> String:
	var pn: Variant = _panel()
	if pn == null or not pn.is_open():
		return ""
	return str(pn.current_kind())

func _close_panel() -> void:
	if _panel_open():
		await _tap_key(KEY_ESCAPE)
		await _frames(2)

# ---------------------------------------------------------------------------
# 主流程
# ---------------------------------------------------------------------------

func _run() -> void:
	var packed: PackedScene = load("res://scenes/main.tscn")
	main = packed.instantiate()
	root.add_child(main)
	await _frames(4)
	check(main.get_menu_screen() != null, "主菜单已显示")
	await _shot("01_main_menu")

	# ---- 建角 ----
	await _click_button("新游戏")
	await _frames(3)
	var creation = main.get_creation_screen()
	check(creation != null, "建角界面打开")
	await _shot("02_creation")

	# 姓名输入框：点击后真实键入 ASCII 名字
	var name_edit: LineEdit = _find_line_edit(creation)
	if name_edit != null:
		await _click_at(name_edit.get_global_rect().get_center())
		await _type_text("LinQing")
		await _frames(1)
		check(name_edit.text == "LinQing", "键入姓名成功 (text=%s)" % name_edit.text)
	else:
		check(false, "找到姓名输入框")

	# 选择出身「修仙世家」（青木剑+布衣起手）与木灵根
	await _click_near_label("修仙世家", "选择")
	await _frames(2)
	await _click_button("木")
	await _frames(2)
	# 根骨 +5（点击根骨行的 ＋ 按钮 5 次）
	for i in 5:
		await _click_button("＋", 0)
		await _frames(1)
	await _shot("03_creation_filled")
	var profile: Dictionary = creation.build_profile()
	check(str(profile.get("name", "")) == "LinQing", "档案姓名=%s" % str(profile.get("name", "")))
	check(str(profile.get("origin", "")) != "", "已选择出身: %s" % str(profile.get("origin", "")))
	check(creation.validate() == "", "建角校验通过")

	await _click_button("踏入大荒")
	await _frames(6)
	check(main.is_game_active(), "进入游戏主屏")
	game = main.get_game_screen()
	check(game != null, "GameScreen 存在")
	if game == null:
		_finish()
		return
	check(game.get_world() != null and game.get_hud() != null, "世界渲染与 HUD 已创建")
	await _frames(10)
	await _shot("04_village_start")
	var v0 := _view()
	check(str(v0.get("map", "")) == "map.shidengdu", "起始地图 石灯渡")
	check(str(v0.get("player", {}).get("name", "")) == "LinQing", "玩家名 LinQing")

	# 验证鼠标注入驱动瞄准（鼠标移到玩家右侧 → aim.x > 0）
	var ppx := _player_px()
	_mouse_move(ppx + Vector2(120.0, 0.0))
	await _frames(4)
	var aim_now: Dictionary = _view().get("player", {}).get("aim", {})
	check(float(aim_now.get("x", 0)) > 0.0, "鼠标瞄准方向生效 (aim=%s)" % str(aim_now))

	# ---- 走到悬赏板并接榜 ----
	await _drive_to(_tile_px(Vector2i(21, 13)), 12.0, 900)
	var v_near := _view()
	var interact: Variant = v_near.get("interact", null)
	check(interact is Dictionary and str((interact as Dictionary).get("kind", "")) == "bounty_board", "已走到悬赏板附近 (interact=%s)" % str(interact))
	await _shot("05_village_board_prompt")
	await _tap_key(KEY_G)
	await _frames(4)
	check(_panel_open() and _panel_kind() == "quests", "按 G 打开悬赏面板")
	await _shot("06_quest_panel")
	var accepted_ok := await _click_button_until("接取悬赏", func() -> bool: return _quest_state() == "active")
	var qstate := _quest_state()
	check(accepted_ok and qstate == "active", "点击「接取悬赏」后任务进行中 (state=%s)" % qstate)
	await _shot("07_quest_accepted")
	await _close_panel()
	check(not _panel_open(), "Esc 关闭悬赏面板")

	# ---- 前往传送点进入黑风林 ----
	await _drive_to(_tile_px(Vector2i(21, 14)), 10.0, 300)
	await _drive_to(_tile_px(Vector2i(37, 14)), 14.0, 2400)
	check(str(_view().get("map", "")) == "map.shidengdu", "到达石桥东端传送点")
	await _shot("08_village_portal")
	await _tap_key(KEY_G)
	await _frames(8)
	check(str(_view().get("map", "")) == "map.heifenglin", "按 G 过桥进入黑风林 (map=%s)" % str(_view().get("map", "")))
	await _frames(20)
	await _shot("09_forest_enter")

	# ---- 黑风林：自动战斗推进（真实按键/鼠标） ----
	var loop := await _forest_loop()
	check(loop, "黑风林全流程完成（击败狼王并回到石灯渡）")
	check(_quest_state() == "completed", "任务状态=completed（已击败狼王）(state=%s)" % _quest_state())
	var v_after_boss := _view()
	check(int(v_after_boss.get("player", {}).get("karma", 0)) >= 30, "击败首领获得功德 (karma=%d)" % int(v_after_boss.get("player", {}).get("karma", 0)))
	check(str(v_after_boss.get("map", "")) == "map.shidengdu", "已返回石灯渡 (map=%s)" % str(v_after_boss.get("map", "")))

	# ---- 回悬赏板领奖 ----
	await _drive_to(_tile_px(Vector2i(21, 13)), 12.0, 2400)
	await _tap_key(KEY_G)
	await _frames(4)
	check(_panel_open() and _panel_kind() == "quests", "再次打开悬赏面板")
	await _shot("13_quest_claimable")
	var claimed_ok := await _click_button_until("领取奖赏", func() -> bool: return _panel_kind() == "settlement")
	check(claimed_ok and _panel_open() and _panel_kind() == "settlement", "领奖后弹出结算面板")
	await _shot("14_settlement")
	await _click_button("继续")
	await _frames(3)
	var v_claimed := _view()
	check(_quest_state() == "claimed", "任务状态=claimed")
	var copper_after := int(v_claimed.get("player", {}).get("copper", 0))
	var inv: Array = v_claimed.get("inventory", [])
	check(_has_item(inv, "item.potion_mana"), "领到回气丹奖励")
	check(int(v_claimed.get("player", {}).get("karma", 0)) >= 30, "功德累计 %d" % int(v_claimed.get("player", {}).get("karma", 0)))

	# ---- 行囊与装备 ----
	await _tap_key(KEY_I)
	await _frames(4)
	check(_panel_open() and _panel_kind() == "inventory", "按 I 打开行囊面板")
	await _shot("15_inventory")
	var equipped_before := int(v_claimed.get("player", {}).get("attack", 0))
	var eq_clicked := false
	for attempt in 8:
		if await _click_button("装备"):
			eq_clicked = true
			await _frames(5)
		else:
			break
	check(eq_clicked, "行囊面板中点击「装备」")
	var v_eq := _view()
	check(int(v_eq.get("player", {}).get("attack", 0)) > equipped_before or _any_equipped(v_eq), "装备后属性/装备槽更新 (attack %d -> %d)" % [equipped_before, int(v_eq.get("player", {}).get("attack", 0))])
	await _shot("16_inventory_equipped")
	await _close_panel()


	# ---- M3 修炼：按 C 打开修炼面板 → 闭关 90 日（修为累积/自动精进）→ 关面板继续检测 ----
	await _tap_key(KEY_C)
	await _frames(4)
	check(_panel_kind() == "cultivate", "按 C 打开修炼面板")
	await _shot("23_cultivation_panel")
	var cult_before: Dictionary = _view().get("player", {}).get("cultivation", {})
	var pts_before := int(cult_before.get("points", 0))
	var realm_before := str(cult_before.get("label", ""))
	var retreat_clicked := await _click_button_until("闭关 90 日", func() -> bool: return _panel_kind() == "cultivate" and (int(_view().get("player", {}).get("cultivation", {}).get("points", 0)) != pts_before or str(_view().get("player", {}).get("cultivation", {}).get("label", "")) != realm_before))
	check(retreat_clicked, "点击「闭关 90 日」后修为推进 (before=%s %d)" % [realm_before, pts_before])
	var cult_after: Dictionary = _view().get("player", {}).get("cultivation", {})
	var realm_after := str(cult_after.get("label", ""))
	check(realm_after != realm_before or int(cult_after.get("points", 0)) > pts_before, "闭关后境界/修为提升 (%s → %s)" % [realm_before, realm_after])
	var can_bt: bool = bool(cult_after.get("can_breakthrough", false))
	check(can_bt, "闭关后修为圆满、可冲关 (label=%s full=%s block=%s)" % [realm_after, str(cult_after.get("is_full", false)), str(cult_after.get("block_reason", null))])
	await _shot("24_cultivation_breakthrough_ready")
	if can_bt:
		var chance_before := int(cult_after.get("breakthrough_chance_bp", 0))
		# 等待按钮可用（施法收招/面板重建可能短暂禁用）
		for w in 60:
			var bt_probe := _find_button("冲关！")
			if bt_probe != null and not bt_probe.disabled:
				break
			await _frames(1)
		var bt_clicked := await _click_button_until("冲关！", func() -> bool: return _panel_kind() == "cultivate" and str(_view().get("player", {}).get("cultivation", {}).get("label", "")) != realm_after)
		var cult_bt: Dictionary = _view().get("player", {}).get("cultivation", {})
		var realm_bt := str(cult_bt.get("label", ""))
		check(bt_clicked and realm_bt != realm_after, "点击「冲关！」后境界突破 (%s → %s, 成功率 %.1f%%)" % [realm_after, realm_bt, float(chance_before) / 100.0])
		check(str(cult_bt.get("realm", "")) == "foundation" or str(cult_bt.get("realm", "")) == "qi_refining", "冲关后境界合法 (realm=%s)" % str(cult_bt.get("realm", "")))
		await _shot("25_cultivation_breakthrough_result")
	await _close_panel()

	# ---- 存读档：保存到槽位 1 ----
	await _tap_key(KEY_K)
	await _frames(4)
	check(_panel_open() and _panel_kind() == "save", "按 K 打开存读档面板")
	await _shot("17_save_panel")
	var saved_ok := await _click_button_until("保存", func() -> bool: return _panel_kind() == "save" and _msg_visible_ok())
	await _frames(2)
	await _shot("18_save_done")
	check(saved_ok, "点击「保存」后存读档面板出现成功提示")
	var session: GameSession = main.get_session()
	var slots: Variant = _parse(session.list_slots())
	check(slots is Array and (slots as Array).size() == 3 and bool((slots as Array)[0].get("exists", false)), "槽位 1 已写入")
	var tick_saved := int(_view().get("tick", 0))
	var copper_saved := int(_view().get("player", {}).get("copper", 0))
	await _close_panel()

	# ---- 暂停菜单 → 返回主菜单 → 读取存档恢复 ----
	await _tap_key(KEY_ESCAPE)
	await _frames(4)
	check(_panel_open() and _panel_kind() == "pause", "Esc 打开暂停菜单")
	check(game.is_paused(), "暂停菜单冻结模拟")
	await _shot("19_pause_menu")
	var tick_paused_a := int(_view().get("tick", 0))
	await _frames(30)
	var tick_paused_b := int(_view().get("tick", 0))
	check(tick_paused_a == tick_paused_b, "暂停期间 tick 不推进 (%d == %d)" % [tick_paused_a, tick_paused_b])
	await _click_button("返回主菜单")
	await _frames(6)
	check(not main.is_game_active(), "返回主菜单")
	check(main.get_menu_screen() != null, "主菜单重新显示")
	await _shot("20_back_to_menu")

	await _click_button("读取存档")
	await _frames(4)
	check(main.get_menu_screen() != null and main.get_node_or_null("MenuPanels") != null, "主菜单读档面板打开")
	await _shot("21_menu_load_panel")
	var load_btn := _find_button("读取", 0)
	check(load_btn != null and not load_btn.disabled, "槽位 1 的读取按钮可用")
	await _click_button("读取", 0)
	await _frames(10)
	check(main.is_game_active(), "读取存档后进入游戏主屏")
	game = main.get_game_screen()
	await _frames(10)
	await _shot("22_loaded_game")
	var v_loaded := _view()
	check(str(v_loaded.get("player", {}).get("name", "")) == "LinQing", "读档恢复姓名")
	check(int(v_loaded.get("player", {}).get("copper", 0)) == copper_saved, "读档恢复铜钱 (%d == %d)" % [int(v_loaded.get("player", {}).get("copper", 0)), copper_saved])
	check(int(v_loaded.get("player", {}).get("karma", 0)) >= 30, "读档恢复功德")
	check(int(v_loaded.get("tick", 0)) >= tick_saved, "读档恢复时间线 (tick %d >= %d)" % [int(v_loaded.get("tick", 0)), tick_saved])
	check(_quest_state() == "claimed", "读档恢复任务状态 claimed")
	check(str(v_loaded.get("map", "")) == "map.shidengdu", "读档恢复地图 石灯渡")
	check(_any_equipped(v_loaded), "读档恢复已穿戴装备")
	print("  e2e fight frames=", _fight_frames)
	_finish()

func _find_line_edit(node: Node) -> LineEdit:
	if node is LineEdit:
		return node as LineEdit
	for c in node.get_children():
		var r := _find_line_edit(c)
		if r != null:
			return r
	return null

func _quest_state() -> String:
	for q in _view().get("quests", []):
		if q is Dictionary and str((q as Dictionary).get("id", "")) == "quest.shidengdu.wolf_king":
			return str((q as Dictionary).get("state", ""))
	return ""

func _has_item(inv: Array, def_id: String) -> bool:
	for i in inv:
		if i is Dictionary and str((i as Dictionary).get("def_id", "")) == def_id:
			return true
	return false

func _any_equipped(view: Dictionary) -> bool:
	for e in view.get("equipment", []):
		if e is Dictionary and (e as Dictionary).get("item", null) != null:
			return true
	return false

func _finish() -> void:
	print("== e2e result: %d failures, %d screenshots ==" % [failures, _shots.size()])
	_release_keys()
	quit(0 if failures == 0 else 1)

# ---------------------------------------------------------------------------
# 移动
# ---------------------------------------------------------------------------

func _drive_to(target_px: Vector2, stop_px: float, max_frames: int) -> bool:
	var stuck := 0
	var last := _player_px()
	for f in max_frames:
		if game == null or not is_instance_valid(game):
			_release_keys()
			return false
		if _panel_open() or game.is_paused():
			_release_keys()
			return false
		var p := _player_px()
		var d := target_px - p
		if d.length() <= stop_px:
			_release_keys()
			await _frames(2)
			return true
		if p.distance_to(last) < 0.4:
			stuck += 1
		else:
			stuck = 0
			last = p
		var dx := 0
		var dy := 0
		if absf(d.x) > 5.0:
			dx = 1 if d.x > 0.0 else -1
		if absf(d.y) > 5.0:
			dy = 1 if d.y > 0.0 else -1
		if stuck > 24:
			var phase := int(f / 28) % 4
			var ox := dx
			var oy := dy
			if phase == 0:
				dx = oy
				dy = 0
			elif phase == 1:
				dy = ox
				dx = 0
			elif phase == 2:
				dx = -oy
				dy = 0
			else:
				dy = -ox
				dx = 0
			if stuck > 180:
				_release_keys()
				return false
		_set_key(KEY_A, dx < 0)
		_set_key(KEY_D, dx > 0)
		_set_key(KEY_W, dy < 0)
		_set_key(KEY_S, dy > 0)
		await process_frame
	_release_keys()
	return false

# ---------------------------------------------------------------------------
# 战斗（真实按键 + 鼠标）
# ---------------------------------------------------------------------------

func _alive_enemies(view: Dictionary) -> Array:
	var list: Array = []
	for e in view.get("entities", []):
		if e is Dictionary:
			var ed: Dictionary = e
			if str(ed.get("kind", "")) == "enemy" and int(ed.get("hp", 0)) > 0 and not bool(ed.get("hidden", false)):
				list.append(ed)
	return list

func _sub_px(p: Variant) -> Vector2:
	if p is Dictionary:
		var d: Dictionary = p
		return Vector2(float(d.get("x", 0)), float(d.get("y", 0))) / SUB_PER_PX
	return Vector2.ZERO

func _enemy_aim(epos_px: Vector2) -> void:
	var cam: Vector2 = game.get_world()._camera
	_mouse_move(epos_px - cam)

func _skill_ready(view: Dictionary, id: String) -> bool:
	for s in view.get("skills", []):
		if s is Dictionary and str((s as Dictionary).get("id", "")) == id:
			return bool((s as Dictionary).get("ready", false))
	return false

func _item_score(it: Dictionary) -> int:
	var b: Dictionary = it.get("bonuses", {})
	return int(b.get("attack", 0)) * 5 + int(b.get("defense", 0)) * 4 + int(b.get("max_hp", 0)) / 4 + int(b.get("max_mp", 0)) / 4 + int(b.get("move_speed", 0)) * 2 + int(b.get("crit_bp", 0)) / 50

## 找到值得穿戴的装备（按槽位比较，只换更强的，避免同分来回换）。
func _best_upgrade(view: Dictionary) -> int:
	var equipment: Array = view.get("equipment", [])
	var best_id := -1
	var best_gain := 0
	for it in view.get("inventory", []):
		if not (it is Dictionary):
			continue
		var item: Dictionary = it
		if str(item.get("kind", "")) != "equipment" or bool(item.get("equipped", false)):
			continue
		var slot := str(item.get("slot", ""))
		var cur: Variant = null
		if slot == "":
			# 饰品：优先空槽，否则较弱的一件
			var a1: Variant = null
			var a2: Variant = null
			for e in equipment:
				if not (e is Dictionary):
					continue
				var ed: Dictionary = e
				if str(ed.get("slot", "")) == "accessory1":
					a1 = ed.get("item", null)
				elif str(ed.get("slot", "")) == "accessory2":
					a2 = ed.get("item", null)
			if a1 == null or a2 == null:
				cur = null
			elif _item_score(a1) <= _item_score(a2):
				cur = a1
			else:
				cur = a2
		else:
			for e in equipment:
				if e is Dictionary and str((e as Dictionary).get("slot", "")) == slot:
					cur = (e as Dictionary).get("item", null)
		var score := _item_score(item)
		var gain := score - (_item_score(cur) if cur is Dictionary else 0)
		if gain > best_gain:
			best_gain = gain
			best_id = int(item.get("instance_id", -1))
	return best_id

## 打开行囊，把更强的掉落装到对应槽位，再关闭面板。
func _equip_upgrades() -> void:
	var v0 := _view()
	if _best_upgrade(v0) < 0:
		return
	await _tap_key(KEY_I)
	await _frames(3)
	if not (_panel_open() and _panel_kind() == "inventory"):
		return
	for iter in 16:
		var v := _view()
		var target := _best_upgrade(v)
		if target < 0:
			break
		# 第 n 个可用的「装备」按钮对应第 n 件未装备的装备
		var ord := 0
		for it in v.get("inventory", []):
			if not (it is Dictionary):
				continue
			var id: Dictionary = it
			if int(id.get("instance_id", -1)) == target:
				break
			if str(id.get("kind", "")) == "equipment" and not bool(id.get("equipped", false)):
				ord += 1
		var btns := _enabled_buttons("装备")
		if ord >= btns.size():
			break
		await _click_at((btns[ord] as Button).get_global_rect().get_center())
		await _frames(5)
	await _tap_key(KEY_ESCAPE)
	await _frames(2)

func _use_heal_item() -> bool:
	if _view().flags.get("in_combat", false):
		return false
	var has_heal := false
	for it in _view().get("inventory", []):
		if it is Dictionary:
			var id: Dictionary = it
			if str(id.get("kind", "")) == "consumable" and str(id.get("use_text", "")).contains("气血") and int(id.get("quantity", 0)) > 0:
				has_heal = true
	if not has_heal:
		return false
	await _tap_key(KEY_I)
	await _frames(3)
	if not (_panel_open() and _panel_kind() == "inventory"):
		return false
	var clicked := await _click_button("使用")
	await _frames(4)
	await _tap_key(KEY_ESCAPE)
	await _frames(3)
	return clicked

func _meditate(seconds: float) -> void:
	await _tap_key(KEY_Z)
	await _frames(int(seconds * 60.0))
	await _tap_key(KEY_Z)
	await _frames(2)

func _rest_up() -> void:
	var v := _view()
	var p: Dictionary = v.get("player", {})
	if bool(v.get("flags", {}).get("in_combat", false)):
		return
	await _equip_upgrades()
	for h in 2:
		v = _view()
		p = v.get("player", {})
		if int(p.get("hp", 0)) * 100 >= int(p.get("max_hp", 1)) * 75:
			break
		if not await _use_heal_item():
			break
	for k in 2:
		v = _view()
		p = v.get("player", {})
		var hp_ok := int(p.get("hp", 0)) * 100 >= int(p.get("max_hp", 1)) * 95
		var mp_ok := int(p.get("mp", 0)) * 100 >= int(p.get("max_mp", 1)) * 85
		if hp_ok and mp_ok:
			break
		await _meditate(2.0)
		v = _view()
		if int(v.get("player", {}).get("hp", 0)) <= int(p.get("hp", 0)):
			break

## 单帧战斗决策；返回 true 表示附近已无交战目标。
func _fight_step() -> bool:
	var v := _view()
	var enemies := _alive_enemies(v)
	if enemies.is_empty():
		_release_keys()
		return true
	var ppos := _sub_px(v.get("player", {}).get("pos", {}))
	var best: Dictionary = {}
	var best_d := 1e9
	for e in enemies:
		var ed: Dictionary = e
		var ep := _sub_px(ed.get("pos", {}))
		var dd := ppos.distance_to(ep)
		if dd < best_d:
			best_d = dd
			best = ed
	var epos := _sub_px(best.get("pos", {}))
	var d := epos - ppos
	var dist := d.length()
	var in_combat := bool(v.get("flags", {}).get("in_combat", false))
	if not in_combat and dist > 260.0:
		_release_keys()
		return true
	# 1) 躲避预警
	var tg: Variant = best.get("telegraph", null)
	if tg is Dictionary:
		var td: Dictionary = tg
		var tpos := _sub_px(td.get("pos", {}))
		var trad := float(int(td.get("radius", 0))) / SUB_PER_PX
		var shape := str(td.get("shape", "circle"))
		var danger := false
		if shape == "circle":
			danger = ppos.distance_to(tpos) <= trad + 14.0
		elif shape == "line":
			danger = dist <= trad + 30.0
		if danger:
			var away := ppos - tpos
			if shape == "line":
				away = Vector2(-d.y, d.x)
			if away.length() < 1.0:
				away = Vector2(1.0, 0.0)
			_set_key(KEY_A, away.x < -0.3)
			_set_key(KEY_D, away.x > 0.3)
			_set_key(KEY_W, away.y < -0.3)
			_set_key(KEY_S, away.y > 0.3)
			return false
	# 2) 瞄准 + 技能
	_enemy_aim(epos)
	var p: Dictionary = v.get("player", {})
	if _skill_ready(v, SKILL_R) and int(p.get("shield", 0)) == 0 and dist < 240.0:
		await _tap_key(KEY_R)
	if _skill_ready(v, SKILL_E) and dist < 190.0:
		await _tap_key(KEY_E)
	if _skill_ready(v, SKILL_Q) and dist < 260.0:
		await _tap_key(KEY_Q)
	# 3) 近身普攻（左键点击）
	if _skill_ready(v, SKILL_BASIC) and dist < 48.0:
		var cam: Vector2 = game.get_world()._camera
		await _click_at(epos - cam)
	# 4) 走位：靠近目标；技能都在冷却且贴脸时后撤风筝（玩家 48 > 妖狼 42 单位/刻）
	if dist > 44.0:
		_set_key(KEY_A, d.x < -6.0)
		_set_key(KEY_D, d.x > 6.0)
		_set_key(KEY_W, d.y < -6.0)
		_set_key(KEY_S, d.y > 6.0)
	elif not _skill_ready(v, SKILL_BASIC) and not _skill_ready(v, SKILL_Q) and not _skill_ready(v, SKILL_E):
		_set_key(KEY_A, d.x > 6.0)
		_set_key(KEY_D, d.x < -6.0)
		_set_key(KEY_W, d.y > 6.0)
		_set_key(KEY_S, d.y < -6.0)
	else:
		_release_keys()
	return false

## 清掉当前附近敌人；返回是否全部清理/脱离交战。
func _fight_until_clear(max_frames: int) -> bool:
	for f in max_frames:
		_fight_frames += 1
		if f > 0 and f % 900 == 0:
			var pv: Dictionary = _view().get("player", {})
			print("  .. fight f=", f, " hp=", int(pv.get("hp", 0)), " mp=", int(pv.get("mp", 0)), " pos=", str(pv.get("pos", {})), " enemies=", _alive_enemies(_view()).size())
		var v := _view()
		if str(v.get("map", "")) != "map.heifenglin":
			_release_keys()
			return true
		var p: Dictionary = v.get("player", {})
		# 濒危：安全时吃药 / 打坐
		if int(p.get("hp", 0)) * 100 < int(p.get("max_hp", 1)) * 40:
			if not bool(v.get("flags", {}).get("in_combat", false)):
				await _use_heal_item()
		if await _fight_step():
			_release_keys()
			return true
		await process_frame
	_release_keys()
	return false

func _walk_waypoints(points: Array, per_max: int) -> bool:
	for pt in points:
		var tile: Vector2i = pt
		var target := _tile_px(tile)
		print("  .. waypoint ", tile, " tick=", int(_view().get("tick", 0)), " map=", str(_view().get("map", "")))
		# 遇敌先打
		for guard in 6:
			var v := _view()
			if str(v.get("map", "")) != "map.heifenglin":
				return true
			var engaged := bool(v.get("flags", {}).get("in_combat", false))
			if engaged:
				await _fight_until_clear(4000)
				await _equip_upgrades()
				continue
			break
		var ok := await _drive_to(target, 12.0, per_max)
		if not ok:
			var v2 := _view()
			if str(v2.get("map", "")) != "map.heifenglin":
				return true
			# 被卡住：若正在交战则先打
			if bool(v2.get("flags", {}).get("in_combat", false)):
				await _fight_until_clear(4000)
				await _equip_upgrades()
	return true

func _go_to_forest() -> bool:
	if str(_view().get("map", "")) == "map.heifenglin":
		return true
	if str(_view().get("map", "")) != "map.shidengdu":
		return false
	await _rest_up()
	await _drive_to(_tile_px(Vector2i(21, 14)), 10.0, 900)
	await _drive_to(_tile_px(Vector2i(37, 14)), 14.0, 2400)
	await _tap_key(KEY_G)
	await _frames(8)
	return str(_view().get("map", "")) == "map.heifenglin"

func _forest_loop() -> bool:
	var approach := [Vector2i(8, 20), Vector2i(14, 20), Vector2i(20, 20), Vector2i(26, 20), Vector2i(30, 20), Vector2i(38, 16)]
	var boss_path := [Vector2i(41, 14), Vector2i(45, 16)]
	for attempt in 5:
		if not await _go_to_forest():
			print("  !! 无法进入黑风林 (attempt ", attempt, ")")
			continue
		await _rest_up()
		await _walk_waypoints(approach, 1200)
		if str(_view().get("map", "")) != "map.heifenglin":
			continue
		await _rest_up()
		await _walk_waypoints(boss_path, 1200)
		if str(_view().get("map", "")) != "map.heifenglin":
			continue
		await _fight_until_clear(9000)
		await _equip_upgrades()
		var st := _quest_state()
		print("  .. attempt ", attempt, " quest=", st, " hp=", int(_view().get("player", {}).get("hp", 0)), " tick=", int(_view().get("tick", 0)))
		if st == "completed":
			await _shot("10_boss_defeated")
			break
		if str(_view().get("map", "")) == "map.heifenglin":
			await _rest_up()
	if _quest_state() != "completed":
		return false
	# 回程：黑风林 → 石灯渡
	if str(_view().get("map", "")) == "map.heifenglin":
		var back := [Vector2i(41, 14), Vector2i(38, 16), Vector2i(30, 20), Vector2i(26, 20), Vector2i(20, 20), Vector2i(14, 20), Vector2i(8, 20), Vector2i(3, 20)]
		await _walk_waypoints(back, 1400)
		if str(_view().get("map", "")) == "map.heifenglin":
			await _drive_to(_tile_px(Vector2i(2, 20)), 10.0, 400)
			await _tap_key(KEY_G)
			await _frames(8)
	if str(_view().get("map", "")) != "map.shidengdu":
		return false
	await _shot("11_back_in_village")
	# 回村内悬赏板
	await _drive_to(_tile_px(Vector2i(36, 14)), 12.0, 1200)
	await _drive_to(_tile_px(Vector2i(21, 14)), 12.0, 2400)
	await _drive_to(_tile_px(Vector2i(21, 13)), 12.0, 600)
	await _shot("12_village_return")
	return true

extends SceneTree
## UI 冒烟：实例化真实主场景，走 主菜单 → 建角 → 新游戏 → 世界/HUD/面板 → 存读档，
## 确认节点存在、无脚本错误。退出码 0/1。

var failures := 0
var main: Node

func check(cond: bool, msg: String) -> void:
	if cond:
		print("  PASS: ", msg)
	else:
		failures += 1
		print("  FAIL: ", msg)

func _initialize() -> void:
	print("== dhx ui smoke ==")
	_run()

func _run() -> void:
	var packed: PackedScene = load("res://scenes/main.tscn")
	check(packed != null, "main.tscn loads")
	main = packed.instantiate()
	root.add_child(main)
	await process_frame
	await process_frame

	check(main.get_session() != null, "GameSession created in _ready")
	check(main.get_menu_screen() != null, "main menu screen present")
	check(not main.is_game_active(), "game screen not active at menu")

	main.open_creation()
	await process_frame
	var creation = main.get_creation_screen()
	check(creation != null, "creation screen opens")
	if creation != null:
		creation.set_name_text("林青")
		creation.select_origin("cultivation_clan")
		var root_elements: Array[String] = ["wood"]
		creation.set_root("single", root_elements)
		var err: String = creation.validate()
		check(err == "", "creation validates default profile (err=%s)" % err)
		var profile: Dictionary = creation.build_profile()
		check(str(profile.get("name", "")) == "林青", "profile carries name")
		var res: Dictionary = main.start_new_game(2026, profile)
		check(bool(res.get("ok", false)), "start_new_game ok: %s" % str(res.get("error", "")))
	await process_frame
	await process_frame

	check(main.is_game_active(), "game screen active after start")
	var game = main.get_game_screen()
	check(game != null, "game screen node exists")
	if game != null:
		check(game.get_world() != null, "world view exists")
		check(game.get_hud() != null, "hud exists")
		var panels = game.get_panels()
		check(panels != null, "panels node exists")
		for i in 6:
			await process_frame
		var v: Dictionary = game.current_view()
		check(str(v.get("map", "")) == "map.shidengdu", "view reports 石灯渡 (got %s)" % str(v.get("map", "")))
		check(str(v.get("player", {}).get("name", "")) == "林青", "player name in view")
		check(int(v.get("tick", 0)) > 0, "simulation ticks while game screen active (tick=%d)" % int(v.get("tick", 0)))

		panels.open_inventory(v)
		await process_frame
		check(panels.is_open() and panels.current_kind() == "inventory", "inventory panel opens")
		panels.close()
		check(not panels.is_open(), "inventory panel closes")

		panels.open_quests(v)
		await process_frame
		check(panels.current_kind() == "quests", "quests panel opens")
		panels.close()

		panels.open_cultivate(v)
		await process_frame
		check(panels.current_kind() == "cultivate", "cultivation panel opens")
		panels.close()

		panels.open_dialogue("岑婆婆", "孩子，黑风林近来不太平。")
		await process_frame
		check(panels.current_kind() == "dialogue", "dialogue panel opens")
		panels.close()

		panels.open_save()
		await process_frame
		check(panels.current_kind() == "save", "save/load panel opens")
		panels.close()

		panels.open_pause()
		await process_frame
		check(panels.current_kind() == "pause", "pause panel opens")
		panels.close()

		panels.open_settlement("悬赏结算", ["悬赏：悬赏·黑风林除妖", "奖励：铜钱×120"])
		await process_frame
		check(panels.current_kind() == "settlement", "settlement panel opens")
		panels.close()

		var session: GameSession = main.get_session()
		var save_res: Dictionary = JSON.parse_string(session.request_save(1))
		check(bool(save_res.get("ok", false)), "request_save slot 1 ok")
		var tick_before := int(game.current_view().get("tick", 0))
		var load_res: Dictionary = JSON.parse_string(session.load_game(1))
		check(bool(load_res.get("ok", false)), "load_game slot 1 ok")
		var tick_after := int(load_res.get("view", {}).get("tick", -1))
		check(tick_after >= tick_before, "loaded tick consistent (%d -> %d)" % [tick_before, tick_after])

		var hud = game.get_hud()
		hud.add_toast("冒烟测试提示", "info")
		check(hud.toast_count() > 0, "hud accepts toasts")

	print("== ui smoke result: %d failures ==" % failures)
	quit(0 if failures == 0 else 1)

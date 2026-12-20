extends Node
## 根控制器：加载 GDExtension 会话、注册输入动作、在主菜单 / 建角 / 游戏之间切换。

const DhxTheme = preload("res://scripts/theme.gd")
const Backdrop = preload("res://scripts/backdrop.gd")
const CreationScreen = preload("res://scripts/creation.gd")
const GameScreen = preload("res://scripts/game.gd")
const Panels = preload("res://scripts/panels.gd")

var session: GameSession
var menu_screen: Control
var creation_screen: Control
var game_screen: Control
var _menu_panels: Control
## 场景测试在入树前指定独立槽目录，避免覆盖玩家手动存档。
var saves_path := "user://saves"

func _ready() -> void:
	_register_actions()
	session = GameSession.new()
	var data_dir := _resolve_data_dir()
	var saves_dir := ProjectSettings.globalize_path(saves_path)
	if OS.get_cmdline_user_args().has("--selftest"):
		_run_selftest(data_dir)
		return
	var setup_res: Dictionary = _parse_dict(session.setup(data_dir, saves_dir))
	if not bool(setup_res.get("ok", false)):
		_show_setup_error(_err_message(setup_res))
		return
	_show_menu()

## 内容目录：编辑器内为 res://data；导出版为可执行文件同级的 data/ 目录。
func _resolve_data_dir() -> String:
	var project_data := ProjectSettings.globalize_path("res://data")
	if DirAccess.dir_exists_absolute(project_data):
		return project_data
	var exe_data := OS.get_executable_path().get_base_dir().path_join("data")
	if DirAccess.dir_exists_absolute(exe_data):
		return exe_data
	return project_data

## 发行包自检（无头）：可执行文件 --headless -- --selftest
## 验证内容加载、建局、存档、读档往返，输出 DHX_SELFTEST_OK / DHX_SELFTEST_FAIL 后退出。
func _run_selftest(data_dir: String) -> void:
	var save_root := ProjectSettings.globalize_path("user://selftest-saves")
	_remove_dir_recursive(save_root)
	var setup_res: Dictionary = _parse_dict(session.setup(data_dir, save_root))
	if not bool(setup_res.get("ok", false)):
		print("DHX_SELFTEST_FAIL setup: ", _err_message(setup_res))
		get_tree().quit(1)
		return
	var profile := {
		"name": "Selftest",
		"origin": "cultivation_clan",
		"age": 18,
		"spiritual_root": {"kind": "single", "element": "wood"},
		"attributes": {"constitution": 60, "comprehension": 50, "luck": 50, "spirit_sense": 50, "charisma": 50},
	}
	var ng: Dictionary = _parse_dict(session.new_game(2026, JSON.stringify(profile)))
	if not bool(ng.get("ok", false)):
		print("DHX_SELFTEST_FAIL new_game: ", _err_message(ng))
		get_tree().quit(1)
		return
	var v0: Dictionary = ng.get("view", {})
	var villagers := _parse_dict(session.get_village())
	var sects := _parse_dict(session.get_sects())
	var save_res: Dictionary = _parse_dict(session.request_save(1))
	if not bool(save_res.get("ok", false)):
		print("DHX_SELFTEST_FAIL save: ", _err_message(save_res))
		get_tree().quit(1)
		return
	var load_res: Dictionary = _parse_dict(session.load_game(1))
	if not bool(load_res.get("ok", false)):
		print("DHX_SELFTEST_FAIL load: ", _err_message(load_res))
		get_tree().quit(1)
		return
	var v1: Dictionary = load_res.get("view", {})
	var p0: Dictionary = v0.get("player", {})
	var p1: Dictionary = v1.get("player", {})
	var ok: bool = str(v1.get("map", "")) == "map.shidengdu" \
		and sects.get("halls", {}).size() == 4 \
		and _parse_dict(session.get_sects()) == sects \
		and ResourceLoader.exists("res://assets/dahuang/village.png") \
		and ResourceLoader.exists("res://assets/dahuang/residents.png") \
		and ResourceLoader.exists("res://assets/dahuang/meadow.png") \
		and villagers.get("residents", []).size() == 7 \
		and _parse_dict(session.get_village()) == villagers \
		and str(p1.get("name", "")) == "Selftest" \
		and int(p1.get("hp", 0)) == int(p0.get("hp", -1)) \
		and int(v1.get("tick", -1)) == int(v0.get("tick", -2)) \
		and bool(save_res.get("ok", false))
	_remove_dir_recursive(save_root)
	if ok:
		print("DHX_SELFTEST_OK digest=%s map=%s hp=%d tick=%d generation=%d" % [
			str(setup_res.get("digest", "")), str(v1.get("map", "")), int(p1.get("hp", 0)),
			int(v1.get("tick", 0)), int(save_res.get("generation", 0))])
		get_tree().quit(0)
	else:
		print("DHX_SELFTEST_FAIL verify: view mismatch")
		get_tree().quit(1)

func _remove_dir_recursive(path: String) -> void:
	if not DirAccess.dir_exists_absolute(path):
		return
	var d := DirAccess.open(path)
	if d == null:
		return
	d.list_dir_begin()
	var name := d.get_next()
	while name != "":
		if name != "." and name != "..":
			var full := path.path_join(name)
			if d.current_is_dir():
				_remove_dir_recursive(full)
			else:
				d.remove(full)
		name = d.get_next()
	d.list_dir_end()
	DirAccess.remove_absolute(path)

func _exit_tree() -> void:
	if session != null:
		session.shutdown()

# ---------------------------------------------------------------------------
# 对外公开方法（也供 UI 冒烟测试调用）
# ---------------------------------------------------------------------------

func get_session() -> GameSession:
	return session

func is_game_active() -> bool:
	return game_screen != null and is_instance_valid(game_screen)

func get_menu_screen() -> Control:
	return menu_screen

func get_creation_screen() -> Control:
	return creation_screen

func get_game_screen() -> Control:
	return game_screen

func show_main_menu() -> void:
	_show_menu()

func open_creation() -> void:
	_open_creation()

func open_menu_load() -> void:
	if session == null or _menu_panels != null:
		return
	_menu_panels = Panels.new()
	_menu_panels.name = "MenuPanels"
	_menu_panels.setup(session, false)
	_menu_panels.action_load.connect(_on_menu_load)
	_menu_panels.closed.connect(_on_menu_panels_closed)
	add_child(_menu_panels)
	_menu_panels.open_save()

## 用后端校验并开始新游戏；失败时把 error.message 回显到建角界面。
func start_new_game(seed_value: int, profile: Dictionary) -> Dictionary:
	if session == null:
		return {"ok": false, "error": {"code": "no_session", "message": "会话尚未初始化"}}
	var res: Dictionary = _parse_dict(session.new_game(seed_value, JSON.stringify(profile)))
	if bool(res.get("ok", false)):
		_enter_game(res.get("view", {}), false)
	else:
		var msg := _err_message(res)
		if creation_screen != null and is_instance_valid(creation_screen) and creation_screen.has_method("show_error"):
			creation_screen.show_error(msg)
	return res

# ---------------------------------------------------------------------------
# 界面切换
# ---------------------------------------------------------------------------

func _dispose(node: Node) -> void:
	if node != null and is_instance_valid(node):
		var p := node.get_parent()
		if p != null:
			p.remove_child(node)
		node.queue_free()

func _free_screens() -> void:
	_dispose(_menu_panels)
	_menu_panels = null
	_dispose(menu_screen)
	menu_screen = null
	_dispose(creation_screen)
	creation_screen = null
	_dispose(game_screen)
	game_screen = null

func _show_menu() -> void:
	_free_screens()
	var root := Control.new()
	root.name = "MainMenu"
	root.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	root.theme = DhxTheme.make_theme()
	add_child(root)
	menu_screen = root

	var bg = Backdrop.new()
	bg.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	root.add_child(bg)

	var center := CenterContainer.new()
	center.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	center.mouse_filter = Control.MOUSE_FILTER_IGNORE
	root.add_child(center)

	var col := DhxTheme.vbox(12)
	col.alignment = BoxContainer.ALIGNMENT_CENTER
	center.add_child(col)

	var title := DhxTheme.label("凡人问仙录·大荒行", 58, Color(0.94, 0.90, 0.80))
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title.add_theme_color_override("font_outline_color", Color(0.04, 0.04, 0.05, 0.95))
	title.add_theme_constant_override("outline_size", 10)
	title.add_theme_color_override("font_shadow_color", Color(0.0, 0.0, 0.0, 0.6))
	title.add_theme_constant_override("shadow_offset_x", 3)
	title.add_theme_constant_override("shadow_offset_y", 4)
	col.add_child(title)

	var sub := DhxTheme.label("大荒历 · 石灯渡篇　—　凡人亦可问长生", 20, DhxTheme.JADE_BRIGHT)
	sub.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	col.add_child(sub)

	var gap := Control.new()
	gap.custom_minimum_size = Vector2(0.0, 14.0)
	gap.mouse_filter = Control.MOUSE_FILTER_IGNORE
	col.add_child(gap)

	var paper := PanelContainer.new()
	paper.theme_type_variation = &"PaperPanel"
	paper.custom_minimum_size = Vector2(430.0, 0.0)
	paper.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	col.add_child(paper)

	var box := DhxTheme.vbox(12)
	paper.add_child(box)

	var tagline := DhxTheme.paper_label("一卷残简，半盏孤灯。
踏入大荒，且看凡人如何问仙。", 16, DhxTheme.PAPER_INK_DIM)
	tagline.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	box.add_child(tagline)

	var new_btn := DhxTheme.button("新游戏", "PrimaryButton")
	new_btn.name = "NewGameButton"
	new_btn.custom_minimum_size = Vector2(0.0, 46.0)
	new_btn.pressed.connect(_open_creation)
	box.add_child(new_btn)

	var load_btn := DhxTheme.button("读取存档", "PaperButton")
	load_btn.name = "LoadGameButton"
	load_btn.custom_minimum_size = Vector2(0.0, 42.0)
	load_btn.pressed.connect(open_menu_load)
	box.add_child(load_btn)

	var quit_btn := DhxTheme.button("退出", "PaperButton")
	quit_btn.name = "QuitButton"
	quit_btn.custom_minimum_size = Vector2(0.0, 42.0)
	quit_btn.pressed.connect(_on_quit)
	box.add_child(quit_btn)

	var hint := DhxTheme.label("WASD 移动 · 鼠标瞄准 · 左键普攻 · 右键格挡 · Q/E/R/F 神通 · Space 遁术
G 交互 · Z 打坐 · I 行囊 · M 悬赏 · K 存读档 · Esc 暂停", 14, DhxTheme.MUTED)
	hint.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	col.add_child(hint)

	var ver := DhxTheme.label("M1 垂直切片 · 桥接 v%s" % str(session.version()), 12, Color(0.55, 0.52, 0.46))
	ver.anchor_left = 1.0
	ver.anchor_top = 1.0
	ver.anchor_right = 1.0
	ver.anchor_bottom = 1.0
	ver.offset_left = -320.0
	ver.offset_right = -26.0
	ver.offset_top = -34.0
	ver.offset_bottom = -14.0
	ver.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	root.add_child(ver)

func _open_creation() -> void:
	_free_screens()
	var creation = CreationScreen.new()
	creation.name = "CreationScreen"
	var opts: Dictionary = _parse_dict(session.creation_options())
	creation.setup(opts)
	creation.submitted.connect(_on_creation_submitted)
	creation.back_requested.connect(_show_menu)
	add_child(creation)
	creation_screen = creation

func _on_creation_submitted(seed_value: int, profile: Dictionary) -> void:
	start_new_game(seed_value, profile)

func _enter_game(initial_view: Dictionary, loaded_fallback: bool) -> void:
	_free_screens()
	var game = GameScreen.new()
	game.name = "GameScreen"
	game.setup(session, initial_view)
	game.return_to_menu_requested.connect(_on_return_to_menu)
	add_child(game)
	game_screen = game
	if loaded_fallback:
		game.show_toast("最新一代存档损坏，已自动回退到上一代存档。", "warn")

func _on_return_to_menu() -> void:
	if session != null:
		session.shutdown()
	_show_menu()

func _on_quit() -> void:
	get_tree().quit(0)

func _on_menu_load(slot: int) -> void:
	var res: Dictionary = _parse_dict(session.load_game(slot))
	if bool(res.get("ok", false)):
		var fallback := bool(res.get("used_fallback", false))
		_dispose(_menu_panels)
		_menu_panels = null
		_enter_game(res.get("view", {}), fallback)
	else:
		if _menu_panels != null and is_instance_valid(_menu_panels):
			_menu_panels.notify_load_error(_err_message(res))

func _on_menu_panels_closed(_kind: String) -> void:
	_dispose(_menu_panels)
	_menu_panels = null

func _show_setup_error(message: String) -> void:
	var root := Control.new()
	root.name = "SetupError"
	root.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	root.theme = DhxTheme.make_theme()
	add_child(root)
	var bg := ColorRect.new()
	bg.color = Color(0.06, 0.055, 0.05)
	bg.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	root.add_child(bg)
	var center := CenterContainer.new()
	center.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	root.add_child(center)
	var panel := PanelContainer.new()
	panel.custom_minimum_size = Vector2(560.0, 0.0)
	center.add_child(panel)
	var box := DhxTheme.vbox(14)
	panel.add_child(box)
	box.add_child(DhxTheme.label("启动失败", 30, DhxTheme.CINNABAR))
	box.add_child(DhxTheme.label("无法加载内容数据（res://data 或可执行文件同级的 data 目录）或初始化 GDExtension 会话：", 16, DhxTheme.PAPER))
	var msg := DhxTheme.label(message, 16, DhxTheme.GOLD)
	msg.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	box.add_child(msg)
	var quit_btn := DhxTheme.button("退出", "PrimaryButton", 140.0)
	quit_btn.pressed.connect(_on_quit)
	box.add_child(quit_btn)

# ---------------------------------------------------------------------------
# 输入动作（运行时注册，不写死进 project.godot）
# ---------------------------------------------------------------------------

func _register_actions() -> void:
	_add_key_action("dhx_move_up", [KEY_W])
	_add_key_action("dhx_move_down", [KEY_S])
	_add_key_action("dhx_move_left", [KEY_A])
	_add_key_action("dhx_move_right", [KEY_D])
	_add_mouse_action("dhx_attack", MOUSE_BUTTON_LEFT)
	_add_mouse_action("dhx_defend", MOUSE_BUTTON_RIGHT)

func _add_key_action(action: StringName, keys: Array) -> void:
	if InputMap.has_action(action):
		return
	InputMap.add_action(action)
	for k in keys:
		var ev := InputEventKey.new()
		ev.keycode = int(k) as Key
		InputMap.action_add_event(action, ev)

func _add_mouse_action(action: StringName, button: int) -> void:
	if InputMap.has_action(action):
		return
	InputMap.add_action(action)
	var ev := InputEventMouseButton.new()
	ev.button_index = button as MouseButton
	InputMap.action_add_event(action, ev)

# ---------------------------------------------------------------------------
# JSON 辅助
# ---------------------------------------------------------------------------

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

extends SceneTree
## Headless smoke test: loads the GDExtension and drives the real bridge API.

var failures := 0

func check(cond: bool, msg: String) -> void:
	if cond:
		print("  PASS: ", msg)
	else:
		failures += 1
		print("  FAIL: ", msg)

func _initialize() -> void:
	print("== dhx smoke test ==")
	var session = GameSession.new()
	check(session != null, "GameSession class instantiated")
	check(session.version() == "0.2.0", "bridge version")
	var data_dir := ProjectSettings.globalize_path("res://data")
	var saves_root := ProjectSettings.globalize_path("user://dhx-smoke-saves")
	var setup_res: Dictionary = JSON.parse_string(session.setup(data_dir, saves_root))
	check(setup_res.get("ok", false), "content setup: %s" % str(setup_res))
	var options: Dictionary = JSON.parse_string(session.creation_options())
	check(options.get("origins", []).size() == 5, "creation options list 5 origins")

	var profile := {
		"name": "林青",
		"origin": "cultivation_clan",
		"age": 18,
		"spiritual_root": {"kind": "single", "element": "wood"},
		"attributes": {"constitution": 60, "comprehension": 50, "luck": 50, "spirit_sense": 50, "charisma": 50}
	}
	var new_res: Dictionary = JSON.parse_string(session.new_game(2026, JSON.stringify(profile)))
	check(new_res.get("ok", false), "new_game accepted profile")
	var view: Dictionary = new_res.get("view", {})
	check(view.get("map", "") == "map.shidengdu", "starts in 石灯渡")
	check(int(view.get("player", {}).get("hp", 0)) == 340, "derived hp from attributes (got %s)" % str(view.get("player", {}).get("hp", -1)))
	check(view.get("skills", []).size() == 5, "five skills exposed")
	check(view.get("inventory", []).size() == 2, "starting kit in inventory")

	var map: Dictionary = JSON.parse_string(session.get_map())
	check(map.get("id", "") == "map.shidengdu" and map.get("tiles", []).size() == 30, "map view has 30 rows")

	# Move north for 30 ticks then check position changed.
	var cmd: Dictionary = JSON.parse_string(session.enqueue_command(JSON.stringify({"type": "move", "dx": 0, "dy": -1})))
	check(cmd.get("ok", false), "move command accepted")
	# A single call clamps to 0.25s (anti-spiral); two calls cover 0.5s = 30 ticks.
	var ticks: int = session.step(0.5)
	check(ticks == 15, "step(0.5s) clamps to 15 fixed ticks (got %d)" % ticks)
	ticks += session.step(0.25)
	check(ticks == 30, "0.5s total runs 30 fixed ticks (got %d)" % ticks)
	var v2: Dictionary = JSON.parse_string(session.get_view())
	check(v2.get("player", {}).get("pos", {}).get("y", 99999) < view.get("player", {}).get("pos", {}).get("y", 0), "player moved north")

	# Save into slot 1 and reload.
	var save_res: Dictionary = JSON.parse_string(session.request_save(1))
	check(save_res.get("ok", false), "request_save slot 1: %s" % str(save_res))
	var slots: Array = JSON.parse_string(session.list_slots())
	check(slots.size() == 3 and slots[0].get("exists", false), "list_slots shows slot 1 exists")
	session.shutdown()
	var session2 = GameSession.new()
	var setup2: Dictionary = JSON.parse_string(session2.setup(data_dir, saves_root))
	check(setup2.get("ok", false), "second session setup")
	var load_res: Dictionary = JSON.parse_string(session2.load_game(1))
	check(load_res.get("ok", false), "load_game slot 1: %s" % str(load_res))
	var v3: Dictionary = load_res.get("view", {})
	check(v3.get("tick", 0) == v2.get("tick", -1), "tick restored after reload")
	check(v3.get("player", {}).get("name", "") == "林青", "player name restored")
	check(v3.get("player", {}).get("pos", {}).get("y", 0) == v2.get("player", {}).get("pos", {}).get("y", -1), "position restored")
	var events: Array = JSON.parse_string(session2.drain_events(64))
	check(events is Array, "drain_events returns JSON array")
	session2.shutdown()

	print("== smoke result: %d failures ==" % failures)
	quit(0 if failures == 0 else 1)

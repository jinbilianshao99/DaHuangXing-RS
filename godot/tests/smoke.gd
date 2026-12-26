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
	check(session.version() == "0.10.0", "bridge version")
	var data_dir := ProjectSettings.globalize_path("res://data")
	var saves_root := ProjectSettings.globalize_path("user://dhx-smoke-saves")
	var setup_res: Dictionary = JSON.parse_string(session.setup(data_dir, saves_root))
	check(setup_res.get("ok", false), "content setup: %s" % str(setup_res))
	check(int(setup_res.get("report", {}).get("enemies", 0)) == 10, "content reports ten enemies (four sects, ember fox & iron golem)")
	check(int(setup_res.get("report", {}).get("recipes", 0)) == 5 and int(setup_res.get("report", {}).get("items", 0)) == 33, "content reports 5 recipes and 33 items")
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
	check(view.get("skills", []).size() == 8, "eight skills exposed")
	var prod: Dictionary = view.get("production", {})
	check((prod.get("recipes", []) as Array).size() == 5 and prod.get("job", null) == null, "production view exposes 5 recipes and no job initially")
	var skill_ids: Array = []
	for sk in view.get("skills", []):
		skill_ids.append(str(sk.get("id", "")))
	check("skill.metal.gengjin" in skill_ids and "skill.water.xuanbing" in skill_ids and "skill.wood.rejuvenation" in skill_ids, "new M2 skills exposed")
	check(view.get("inventory", []).size() == 2, "starting kit in inventory")
	var yinqi_view: Dictionary = {}
	for tv in view.get("player", {}).get("techniques", []):
		if str((tv as Dictionary).get("id", "")) == "tech.yinqi":
			yinqi_view = tv
	check(str(yinqi_view.get("combat_summary", "")) == "灵力上限+20", "technique view exposes combat passive summary")
	check(int(yinqi_view.get("proficiency", -1)) == 0 and str(yinqi_view.get("mastery_label", "")) == "入门" and int(yinqi_view.get("mastery_next_threshold", 0)) == 60 and int(yinqi_view.get("mastery_bonus_bp", 0)) == 10000, "technique view exposes entry mastery fields")

	var halls: Dictionary = JSON.parse_string(session.get_sects())
	check(halls.halls.size()==4 and halls.member==null,"four autonomous halls and no compulsory membership")
	var journal: Dictionary = JSON.parse_string(session.get_village())
	check(journal.residents.size()==7 and journal.reserved<=journal.grain,"journal and grain reservations")
	var map: Dictionary = JSON.parse_string(session.get_map())
	check(map.get("id", "") == "map.shidengdu" and map.get("tiles", []).size() == 52, "map view has 52 rows")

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
	check(bool(load_res.get("ok", false)), "load_game slot 1 ok")
	var v3: Dictionary = load_res.get("view", {})
	check(v3.get("tick", 0) == v2.get("tick", -1), "tick restored after reload")
	check(v3.get("player", {}).get("name", "") == "林青", "player name restored")
	check(v3.get("player", {}).get("pos", {}).get("y", 0) == v2.get("player", {}).get("pos", {}).get("y", -1), "position restored")
	var events: Array = JSON.parse_string(session2.drain_events(64))
	check(events is Array, "drain_events returns JSON array")
	session2.shutdown()

	# 复用旧版实际生成的清单与校验和，只在隔离的测试槽位写入新一代。
	var legacy_root := ProjectSettings.globalize_path("user://dhx-smoke-legacy")
	var slot := legacy_root.path_join("slots/slot_1")
	var fixtures := ProjectSettings.globalize_path("res://../fixtures")
	check(DirAccess.make_dir_recursive_absolute(slot.path_join("generations/2")) == OK, "prepare migration directory")
	check(DirAccess.copy_absolute(fixtures.path_join("v070.manifest.json"),slot.path_join("manifest.json")) == OK,"copy legacy manifest")
	check(DirAccess.copy_absolute(fixtures.path_join("v070.world.json"),slot.path_join("generations/2/world.json")) == OK,"copy legacy payload")
	var migration := GameSession.new()
	var setup_old: Dictionary = JSON.parse_string(migration.setup(data_dir, legacy_root))
	check(setup_old.get("ok",false),"legacy store opens")
	var old: Dictionary = JSON.parse_string(migration.load_game(1))
	check(old.get("ok",false) and old.get("view",{}).get("player",{}).get("copper") == 493,"0.7.0 slot and checksum load")
	if old.get("ok",false):
		var written: Dictionary = JSON.parse_string(migration.request_save(2))
		var reread: Dictionary = JSON.parse_string(migration.load_game(2))
		check(written.get("ok",false) and reread.get("ok",false) and reread.view.tick == old.view.tick,"migrated save round trip")
	migration.shutdown()

	print("== smoke result: %d failures ==" % failures)
	quit(0 if failures == 0 else 1)

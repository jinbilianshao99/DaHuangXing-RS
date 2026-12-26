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
	main.saves_path = "user://dhx-ui-smoke-saves"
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

		panels.open_journal("npc.village_head")
		await process_frame
		check(panels.find_child("JournalResidents", true, false).get_child_count() == 7, "journal lists seven local residents")
		check(panels.find_child("InviteMeal", true, false).disabled, "distant invitations disabled")
		check(panels.find_child("ModalPanel",true,false).size.y <= 700, "journal fits at 720p")
		panels.find_child("Society",true,false).pressed.emit()
		await process_frame
		check(panels.find_child("SocietyRows",true,false).get_child_count() == 12, "all practitioners listed")
		check(panels.find_child("ModalPanel",true,false).size.y <= 700, "society fits at 720p")
		var sect_book: Dictionary = JSON.parse_string(str(main.get_session().get_sects()))
		var society: Dictionary = sect_book.get("society", {})
		var halls: Dictionary = sect_book.get("halls", {})
		var living_by_sect := {}
		for p in (society.get("people", {}) as Dictionary).values():
			if p.get("died") == null and p.get("sect") != null:
				var home := str(p.get("sect"))
				living_by_sect[home] = int(living_by_sect.get(home, 0)) + 1
		var owner := "" if society.get("vein") == null else str(society.get("vein"))
		var summary_a: Variant = panels.find_child("SocietyAllianceA", true, false)
		var summary_b: Variant = panels.find_child("SocietyAllianceB", true, false)
		check(summary_a is Label and summary_b is Label, "society renders named alliance summary labels")
		if summary_a is Label and summary_b is Label:
			var text_a := (summary_a as Label).text
			var text_b := (summary_b as Label).text
			var expected_names := {"sect.jianhe": "青玄剑宗", "sect.tiangong": "天工阁", "sect.bailu": "百草灵谷", "sect.wanshou": "万兽山"}
			var parts_a: Array[String] = []
			var parts_b: Array[String] = []
			for site in expected_names:
				var living := int(living_by_sect.get(site, 0))
				var herbs := int((halls.get(site, {}) as Dictionary).get("herbs", -1))
				check(living == 1 and herbs >= 0 and herbs <= 24, "actual %s data: living=%d herbs=%d" % [site, living, herbs])
				var cell := "%s：存活门人 %d　灵草 %d / 24%s" % [expected_names[site], living, herbs, "　◆占据灵脉" if owner == site else ""]
				if site in ["sect.jianhe", "sect.tiangong"]:
					parts_a.append(cell)
				else:
					parts_b.append(cell)
			var expected_a := "同盟：甲盟　%s　｜　%s" % [parts_a[0], parts_a[1]]
			var expected_b := "同盟：乙盟　%s　｜　%s" % [parts_b[0], parts_b[1]]
			check(text_a == expected_a, "society 甲盟 label matches actual roster, herbs and vein (expected=%s got=%s)" % [expected_a, text_a])
			check(text_b == expected_b, "society 乙盟 label matches actual roster, herbs and vein (expected=%s got=%s)" % [expected_b, text_b])
		panels.find_child("OpenDiplomacy",true,false).pressed.emit()
		await process_frame
		var pairs := panels.find_child("AffinityRows",true,false) as Container
		check(pairs != null and pairs.get_child_count() == 6, "all six sect pairs visible before the first day")
		var missions := panels.find_child("EnvoyRows",true,false) as Container
		check(missions != null and missions.get_child_count() == 1, "empty mission list has a hint")
		var modal := panels.find_child("ModalPanel",true,false) as Control
		check(modal.size.x <= 860 and modal.size.y <= 700, "diplomacy page fits at 720p")
		panels.find_child("ReturnSociety",true,false).pressed.emit()
		await process_frame
		check(panels.find_child("SocietyRows",true,false).get_child_count() == 12, "return to full roster from diplomacy")
		panels.find_child("FlipSociety",true,false).pressed.emit()
		await process_frame
		check(panels.find_child("SocietyRows",true,false).get_child_count() == 1, "new world has an empty history hint")
		panels.open_sect("hall.jianhe")
		check(panels.find_child("Sect_join",true,false) == null, "no joining at archive")
		panels.close()
		for branch in ["sect.jianhe","sect.bailu","stele.wuting"]:
			panels.open_sect(branch)
			await process_frame
			var button_id := "Sect_trace_sword" if branch == "stele.wuting" else "Sect_join"
			check(panels.find_child(button_id,true,false) != null, "branch actions visible for "+branch)
			check(panels.find_child("ModalPanel",true,false).size.y <= 700, "branch panel fits at 720p")
			panels.close()
		panels.open_inventory(v)
		await process_frame
		check(panels.is_open() and panels.current_kind() == "inventory", "inventory panel opens")
		var passive_l: Variant = panels.find_child("TechniquePassive_tech_changchun", true, false)
		check(passive_l != null and (passive_l as Label).text.contains("回春治疗+30%") and (passive_l as Label).text.contains("木系直接伤害+10%"), "inventory technique card shows combat passive summary")
		panels.close()
		check(not panels.is_open(), "inventory panel closes")

		# v0.7.0：已习得功法显示熟练度、缩放后被动与耗蓝减免（合成视图仅验证界面绑定）。
		var mastery_v: Dictionary = v.duplicate(true)
		for raw_t in mastery_v.get("player", {}).get("techniques", []):
			if raw_t is Dictionary and str((raw_t as Dictionary).get("id", "")) == "tech.changchun":
				var mt: Dictionary = raw_t
				mt["learned"] = true
				mt["active"] = true
				mt["proficiency"] = 60
				mt["mastery_rank"] = 1
				mt["mastery_label"] = "小成"
				mt["mastery_next_threshold"] = 180
				mt["mastery_bonus_bp"] = 11000
				mt["mastery_cost_discount"] = 1
				mt["combat_summary"] = "气血上限+44 · 木系直接伤害+11% · 回春治疗+33%"
		game.paused = true
		panels.open_inventory(mastery_v)
		await process_frame
		await process_frame
		var mastery_l: Variant = panels.find_child("TechniqueMastery_tech_changchun", true, false)
		check(mastery_l != null and (mastery_l as Label).text.contains("小成 60/180") and (mastery_l as Label).text.contains("被动×110%") and (mastery_l as Label).text.contains("匹配耗蓝-1"), "learned technique shows mastery rank, scaled passive and cost discount")
		var mastery_modal: Variant = panels.find_child("ModalPanel", true, false)
		check(mastery_modal != null and (mastery_modal as Control).size.y <= 700.0, "inventory with learned mastery line stays within 720p budget (h=%.0f)" % ((mastery_modal as Control).size.y if mastery_modal != null else -1.0))
		panels.close()
		game.paused = false

		# 行囊压力布局：24 条物品时面板仍须限制在 720p 内，物品区自身滚动。
		var stress_v: Dictionary = v.duplicate(true)
		var stress_inv: Array = []
		var base_inv: Array = v.get("inventory", [])
		for si in 24:
			if base_inv.is_empty():
				break
			var s_it: Dictionary = (base_inv[si % base_inv.size()] as Dictionary).duplicate(true)
			s_it["instance_id"] = 9000 + si
			s_it["equipped"] = false
			stress_inv.append(s_it)
		stress_v["inventory"] = stress_inv
		# 暂停主循环的视图刷新，避免真实视图把压力测试用的行囊覆盖掉。
		game.paused = true
		panels.open_inventory(stress_v)
		await process_frame
		await process_frame
		var inv_modal: Variant = panels.find_child("ModalPanel", true, false)
		var inv_scroll: Variant = panels.find_child("InventoryScroll", true, false)
		var inv_list: Variant = panels.find_child("InventoryList", true, false)
		check(inv_modal != null and (inv_modal as Control).size.y <= 700.0, "inventory with 24 items stays within 720p budget (h=%.0f)" % ((inv_modal as Control).size.y if inv_modal != null else -1.0))
		check(inv_scroll != null and inv_list != null and (inv_scroll as Control).size.y < (inv_list as Control).size.y, "inventory item list scrolls in bounded area (scroll=%.0f list=%.0f)" % [(inv_scroll as Control).size.y if inv_scroll != null else -1.0, (inv_list as Control).size.y if inv_list != null else -1.0])
		panels.close()
		game.paused = false

		panels.open_quests(v)
		await process_frame
		check(panels.current_kind() == "quests", "quests panel opens")
		panels.close()

		panels.open_cultivate(v)
		await process_frame
		check(panels.current_kind() == "cultivate", "cultivation panel opens")
		check(panels.find_child("RetreatDays1",true,false).disabled and panels.find_child("RefinePill",true,false).disabled, "untrained character cannot refine")
		check(panels.find_child("ModalPanel",true,false).size.y <= 700, "cultivation fits at 720p (h=%.0f)" % panels.find_child("ModalPanel",true,false).size.y)
		var before_day := int(game.current_view().get("calendar",{}).get("day",0))
		panels.find_child("RestDay",true,false).pressed.emit()
		await process_frame
		check(int(game.current_view().get("calendar",{}).get("day",0)) == before_day+1, "rest advances one day")
		panels.close()

		# v0.6.0：工坊配方面板（真实视图无工位时按钮禁用；模拟完工态验证领取按钮）。
		panels.open_production(v)
		await process_frame
		check(panels.current_kind() == "production", "production panel opens")
		check(panels.find_child("RecipeRow_recipe_potion_mana", true, false) != null and panels.find_child("RecipeRow_recipe_golem_plate", true, false) != null, "production panel lists alchemy and forge recipes")
		var craft_btn: Variant = panels.find_child("CraftButton_recipe_potion_mana", true, false)
		check(craft_btn != null and (craft_btn as Button).disabled, "craft button disabled when away from station")
		var ready_v: Dictionary = v.duplicate(true)
		ready_v["production"] = {"recipes": [], "job": {"recipe_id": "recipe.potion_mana", "name": "回气丹", "station": "alchemy_furnace", "station_label": "丹炉", "started_tick": 0, "ready_tick": 300, "remaining_ticks": 0, "progress_bp": 10000, "ready": true, "outputs": [{"item": "item.potion_mana", "name": "回气丹", "qty": 1, "owned": 0}], "at_station": true}}
		game.paused = true
		panels.open_production(ready_v)
		await process_frame
		await process_frame
		var claim_btn: Variant = panels.find_child("ClaimCraftButton", true, false)
		var prod_modal: Variant = panels.find_child("ModalPanel", true, false)
		check(claim_btn != null and not (claim_btn as Button).disabled, "finished job shows enabled claim button at station")
		check(prod_modal != null and (prod_modal as Control).size.y <= 700.0, "production panel fits 720p budget (h=%.0f)" % ((prod_modal as Control).size.y if prod_modal != null else -1.0))
		panels.close()
		game.paused = false

		panels.open_dialogue("岑婆婆", "孩子，黑风林近来不太平。")
		await process_frame
		check(panels.current_kind() == "dialogue", "dialogue panel opens")
		panels.close()

		# M2：八格技能栏、五行徽记与道法图鉴
		var hud = game.get_hud()
		var skill_grid: Variant = hud.find_child("SkillGrid", true, false)
		check(skill_grid != null and (skill_grid as GridContainer).get_child_count() == 8, "hud renders 8 skill slots")
		var skill_bar: Variant = hud.find_child("SkillBar", true, false)
		check(skill_bar != null and (skill_bar as Control).get_global_rect().position.y >= 0.0 and (skill_bar as Control).get_global_rect().end.y <= root.get_visible_rect().size.y + 0.5, "skill bar fits inside viewport")
		var slot4: Variant = hud.find_child("SkillSlot4", true, false)
		check(slot4 != null and str(slot4.skill_name) == "庚金剑气" and str(slot4.element) == "metal", "skill slot shows M2 skill and element")
		panels.open_codex(v)
		await process_frame
		check(panels.current_kind() == "codex", "codex panel opens")
		var codex_grid: Variant = panels.find_child("CodexSkillGrid", true, false)
		check(codex_grid != null and (codex_grid as GridContainer).get_child_count() == 8, "codex lists 8 skills")
		var codex_close: Variant = panels.find_child("CloseButton", true, false)
		check(codex_close != null and (codex_close as Control).get_global_rect().position.y >= 0.0 and (codex_close as Control).get_global_rect().end.y <= root.get_visible_rect().size.y + 0.5, "codex fits inside viewport")
		panels.close()

		# M4：NPC 对话面板（带话题）与功法列表
		var npcs: Array = v.get("npcs", [])
		check(npcs.size() >= 7, "view exposes NPC dialogue entries (%d)" % npcs.size())
		var head: Dictionary = {}
		for n in npcs:
			if str((n as Dictionary).get("def_id", "")) == "npc.village_head":
				head = n
		check(not head.is_empty() and (head.get("topics", []) as Array).size() >= 2, "village head has topics")
		if not head.is_empty():
			panels.open_npc(head)
			await process_frame
			check(panels.current_kind() == "npc", "npc dialogue panel opens")
			panels.notify_dialogue("测试回应")
			check(panels.find_child("DialogueResponse", true, false) != null, "npc response label exists")
			panels.close()
		var techs: Array = v.get("player", {}).get("techniques", [])
		check(techs.size() == 9, "view exposes technique list (%d)" % techs.size())
		var has_tech: bool = bool(v.get("player", {}).get("cultivation", {}).get("has_technique", true))
		check(not has_tech, "new character starts without a technique")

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

		# 只推进已读回的内存世界，保留槽位原状。检查入道和战后两个非初始状态。
		for elapsed in range(1, 17):
			session.enqueue_command(JSON.stringify({"type":"rest_day"}))
			session.step(0.05)
			var live_book: Dictionary = JSON.parse_string(session.get_sects())
			if elapsed == 1:
				panels.open_society()
				var rows := panels.find_child("SocietyRows", true, false) as VBoxContainer
				var independent := false
				for person in live_book.society.people.values():
					if person.manual == null or person.sect != null or person.died != null:
						continue
					for row in rows.get_children():
						if row.get_child(0).text == person.name:
							independent = true
							var job: String = str(live_book.society.assignments.get(live_book.society.people.find_key(person), ""))
							check(not job.is_empty() and row.get_child(6).text == job and row.get_child(6).tooltip_text == job, "NPC assignment reflects actual day")
							check(row.get_child(2).text == "散修", "unaffiliated practitioner remains independent")
				check(independent, "world clock produced a self-taught practitioner")
				panels.close()
			if live_book.society.vein != null:
				break
		var after_war: Dictionary = JSON.parse_string(session.get_sects())
		check(after_war.society.wars > 0, "autonomous war settled")
		panels.open_society()
		await process_frame
		var diplomatic := panels.find_child("SocietyDiplomacy",true,false) as Label
		check(diplomatic != null and diplomatic.text.contains("双盟关系 %d" % after_war.society.relations) and diplomatic.text.contains("停战剩余 %d 天" % after_war.society.truce_days), "postwar relations and truce match simulation")
		check(panels.find_child("ModalPanel",true,false).size.y <= 700,"diplomacy fits after war")
		var marked := 0
		for node_name in ["SocietyAllianceA", "SocietyAllianceB"]:
			var line := panels.find_child(node_name, true, false) as Label
			marked += line.text.count("◆占据灵脉")
			var font := line.get_theme_font("font")
			var width := font.get_string_size(line.text,HORIZONTAL_ALIGNMENT_LEFT,-1,line.get_theme_font_size("font_size")).x
			check(width <= line.size.x and panels.find_child("ModalPanel",true,false).size.x <= 860, "alliance summary fits after war (%d/%d)" % [width,line.size.x])
		check(marked == 1, "exactly one vein holder after war")
		panels.close()

		# 改盟后按实际归属核对摘要，在有使者出访时逐条核对目的地。
		var names := {"sect.jianhe":"青玄剑宗","sect.tiangong":"天工阁","sect.bailu":"百草灵谷","sect.wanshou":"万兽山"}
		var checked_pact := false
		var checked_envoy := false
		for _day in range(360):
			session.enqueue_command(JSON.stringify({"type":"rest_day"}))
			session.step(0.05)
			var current: Dictionary = JSON.parse_string(session.get_sects()).society
			var sides: Dictionary = current.get("alliances",{})
			var destinations: Dictionary = current.get("envoy_targets",{})
			if not checked_pact and sides.get("sect.tiangong",0) == 1:
				panels.open_society()
				await process_frame
				var left := panels.find_child("SocietyAllianceA",true,false) as Label
				var right := panels.find_child("SocietyAllianceB",true,false) as Label
				for site in names:
					check(left.text.contains(names[site]) == (sides[site] == 0) and right.text.contains(names[site]) == (sides[site] == 1), "new alliance includes %s on the correct side" % names[site])
				panels.find_child("OpenDiplomacy",true,false).pressed.emit()
				await process_frame
				var relations := panels.find_child("AffinityRows",true,false) as Container
				var scores: Dictionary = current.get("affinity",{})
				for a in names:
					for b in names:
						if a >= b:
							continue
						var score := int(scores.get(a + "|" + b,0))
						var expected_side := "同盟" if sides[a] == sides[b] else "跨盟"
						var matched := 0
						for pair in relations.get_children():
							var pair_text := _label_text(pair)
							if pair_text.contains(names[a]) and pair_text.contains(names[b]) and pair_text.contains(expected_side) and int(pair.get_child(-1).text) == score:
								matched += 1
						check(matched == 1, "pair %s and %s shows live relationship and score" % [names[a],names[b]])
				checked_pact = true
				panels.close()
			if not checked_envoy and not destinations.is_empty():
				panels.open_society()
				panels.find_child("OpenDiplomacy",true,false).pressed.emit()
				await process_frame
				var visits := panels.find_child("EnvoyRows",true,false) as Container
				check(visits.get_child_count() == destinations.size(), "envoy list has one row per mission")
				for id in destinations:
					var traveller: Dictionary = current.people[id]
					var found := false
					for visit in visits.get_children():
						var line := _label_text(visit)
						if line.contains(traveller.name) and line.contains(names[traveller.sect]) and line.contains(names[destinations[id]]):
							found = true
					check(found, "envoy %s origin and destination match current orders" % traveller.name)
				checked_envoy = true
				panels.close()
			if checked_envoy and checked_pact:
				break
		check(checked_envoy and checked_pact, "autonomous missions and a new pact reached the UI")
		hud.add_toast("冒烟测试提示", "info")
		check(hud.toast_count() > 0, "hud accepts toasts")

	print("== ui smoke result: %d failures ==" % failures)
	quit(0 if failures == 0 else 1)

func _label_text(node: Node) -> String:
	var text := ""
	if node is Label:
		return (node as Label).text
	for child in node.get_children():
		text += _label_text(child)
	return text

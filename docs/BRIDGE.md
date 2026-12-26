# 桥接协议（dhx-godot ↔ Godot）

## 宗门外交与差事

`get_sects().society` 通过四个可省略字段描述战后议盟与出使。客户端只读模拟结果，不能从事件文案推断归属。

| 字段 | 类型与缺省值 | 语义 |
| --- | --- | --- |
| `alliances` | 宗门 ID → 0 或 1，默认空 | 非空时四宗齐全，每盟两宗。缺省甲盟为青玄剑宗、天工阁，乙盟为百草灵谷、万兽山 |
| `affinity` | 宗门对 → −100 至 100，默认空 | 两个不同的宗门 ID 按字典序用 `\|` 相连，缺项视为 0。例如 `sect.bailu\|sect.jianhe` |
| `envoy_targets` | 修士 ID → 宗门 ID，默认空 | 只收录在世使者，目的地必须属于对盟。旧档有出使差事时补选唯一目的地 |
| `talks_due` | 布尔值，默认 false | 停战倒数归零后置位，次日派差前消费一次。与战事、停战倒计时、争端值互斥 |

`get_sects().society` 新增可省略字段 `relations`（−100 至 100，默认 0）、`truce_days`（0 至 30，默认 0）、`assignments`（在世修士 ID 到当天行动说明的映射，默认空）和 `duties`（同键的差事类型映射，默认空；取值 `toil/study/settle/cultivate/train/gather/envoy/guard/haul/tend/rest`）。读取时应处理默认值被省略的情况。停战与交战倒计时不能同时大于零。行动说明只供显示，模拟不解析中文文本；地图出勤、对话与名册读取同一份 `duties`/`assignments` 记录。

山门地图上的门人按当日差事出勤：`gather` 在药田旁（`采药 · 名`），`train/study/settle` 在藏经阁前（`行功 · 名`），`guard` 在山门（`守山 · 名`），`haul` 在仓廪（`运粮 · 名`），`tend` 在环山道（`值守 · 名`）；`envoy` 离山，不在本山门出现，当日只在目标山门以 `envoy.<修士ID>` 的 `使者 · 名` 出勤牌出现。开山收徒日值守弟子在雾汀谷接引，不列本山门。缺 `duties` 的旧档可读，次日结算补齐。


## v0.8.0

按需调用 get_village() 读取在场村民及村账，get_sects() 读取 member、contribution、member_rank、halls 和 society。halls 现含四宗：sect.jianhe/tiangong/bailu/wanshou；society.people、vein、tension、war_days、wars 与 news 同前。迁移白名单接受 0.7.0/0.8.0 官方摘要存档。member_rank 为 0外门/1内门/2真传/3长老，退出师门清零；晋升动作 promote 需本门弟子并满足门贡与境界。society.day 为开局起经过的整日，余数 day % 6 小于 2 时开山。people 以 NPC ID 记录 age_days、died、sect、manual、realm、stage、progress、duty、generation 和 home_map，died 为 null 表示在世；home_map 为已迁入的山门地图 id，null 表示仍居石灯渡。vein 记录灵脉归属，tension、war_days、wars 分别为争端值、剩余战日和已结算战争数，news 按时间正序保留 24 条。村民在石灯渡村账中的 relocated=true 表示已迁出，迁出后不再参与买饭做工与请客；藏经阁 hall.* 使用对应 sect.* 下发门务指令。新命令为 invite_meal（npc）、rest_day、refine_pill、sect（site 和 action）。分院动作是 join、donate、study、leave、attack，遗刻动作是 trace_sword 和 inscribe。交互距离及资源由 Rust 在收到命令时再验。采集仍走 interact，产出 gathered 事件。

版本 **0.7.0**。所有方法在 GDScript 中通过 `GameSession`（GDExtension 注册类）调用；入参与返回值均为 JSON 字符串（Godot 解析后所有数字是 float，整数请用 `int()` 转换）。v0.7.0 方法名与命令不变；`version()` 返回 `"0.7.0"`；`TechniqueView` 增熟练度字段、`combat_summary` 为当前档位缩放后的被动；`SkillView.mana_cost` 为实际耗蓝；事件增 `technique_mastery_up{technique,name,rank,label}`；`PlayerSave.technique_proficiency` 为 `{功法id:累计点}` 映射，缺省空。

权威定义以源码为准：
- 方法签名：`crates/dhx-godot/src/lib.rs`
- 视图结构：`crates/dhx-model/src/view.rs`、`crates/dhx-model/src/save.rs`
- 命令枚举：`crates/dhx-model/src/command.rs`
- 事件枚举：`crates/dhx-model/src/event.rs`
- 技能/状态参数：`data/skills.toml`、`crates/dhx-content/src/types.rs`

## 1. 会话方法

| 方法 | 说明 | 返回 |
|---|---|---|
| `version()` | 桥接版本字符串 | `"0.7.0"` |
| `setup(data_dir, saves_root)` | 加载内容定义并记住存档目录；每会话调用一次 | `{"ok":true,"digest":"…","report":{skills,items,enemies,quests,maps}}` 或错误对象 |
| `creation_options()` | 建角选项 | `{"origins":[{"id","label","desc","copper"}],"attribute_min":1,"attribute_max":100,"attribute_base":50,"creation_pool":10,"age_min":16,"age_max":30}` |
| `new_game(seed:int, profile_json)` | 新建游戏 | `{"ok":true,"view":ViewSnapshot}` 或 error |
| `load_game(slot:int)` | 读取 1–3 号槽 | `{"ok":true,"view":…,"used_fallback":bool,"generation":int}` 或 error |
| `enqueue_command(cmd_json)` | 入队命令（下一 tick 执行） | `{"ok":true}` 或 error |
| `step(delta:float)` | 推进模拟；单次最多 0.25s（15 tick），固定 60Hz 累积 | 本次执行 tick 数 |
| `get_view()` | 只读视图快照 | ViewSnapshot JSON（无游戏时 `{}`） |
| `get_map()` | 当前地图地形（切图后重新获取） | MapView JSON |
| `drain_events(max:int)` | 取出最多 max 条领域事件 | `[DomainEvent…]` |
| `request_save(slot:int)` | 原子保存到槽位 | `{"ok":true,"slot","generation","hash","payload_len"}` 或 error |
| `list_slots()` | 三槽元数据 | `[{"slot","exists","corrupt","manifest":…}]` |
| `inspect_slot(slot:int)` | 校验单槽负载 | `{"ok":true,"inspect":{…}}` 或 error |
| `is_loaded()` | 是否有活动会话 | bool |
| `state_hash()` | 权威状态哈希 | String |
| `shutdown()` | 丢弃当前会话 | void |

错误统一为 `{"ok":false,"error":{"code":"…","message":"…"}}`，`message` 可直接展示。

## 2. 命令（cmd_json）

```json
{"type":"move","dx":-1,"dy":0}
{"type":"aim","dx":320,"dy":-180}
{"type":"cast","skill":"skill.metal.gengjin"}
{"type":"defend","on":true}
{"type":"interact"}
{"type":"pickup","drop":100050}
{"type":"equip","item":1}
{"type":"unequip","slot":"main_weapon"}
{"type":"use_item","item":1}
{"type":"accept_quest","quest":"quest.shidengdu.wolf_king"}
{"type":"claim_quest","quest":"quest.shidengdu.wolf_king"}
{"type":"meditate","on":true}
{"type":"breakthrough"}
{"type":"advance_world","days":90}
{"type":"talk","npc":"npc.village_head","topic":"yinqi"}
{"type":"learn_technique","item":4}
{"type":"set_technique","technique":"tech.changchun"}
{"type":"start_craft","recipe":"recipe.potion_mana"}
{"type":"cancel_craft"}
{"type":"claim_craft"}
```

- `move` 为按住语义，松开发 `dx=0,dy=0`；`aim` 任意长度内部归一化；`defend on=true` 格挡，格挡时不能施法。
- `equip/use_item/learn_technique` 的 `item` 是 `inventory[].instance_id`。
- 八个技能 id 与默认键：`skill.attack.basic`(LMB)、`skill.sword.qingyuan`(Q·木)、`skill.fire.fireball`(E·火)、`skill.water.xuanbing`(V·水)、`skill.metal.gengjin`(T·金)、`skill.wood.rejuvenation`(X·木)、`skill.support.spirit_shield`(R·土)、`skill.movement.dun`(F/Space)。
- 校验失败不中断游戏，产生 `error` 事件（`code` 如 `on_cooldown`、`insufficient_mana`、`busy`、`full_health`、`not_near_board`、`inventory_full`、`no_technique`、`technique_insufficient`、`wrong_element`、`realm_too_low` 等）。

## 3. ViewSnapshot 字段

```text
revision, tick, map, map_name,
calendar{year,month,day,hour,minute}, calendar_text,
player{
  id, name, origin, origin_label, age, spiritual_root{kind,element|first,second}, spiritual_root_label,
  realm, realm_label,
  cultivation{realm,realm_label,stage,stage_label,label,points,threshold,progress_bp,is_full,
              needs_breakthrough,env_bp,env_label,rate_per_second,age_years,age_minutes,
              lifespan_years,remaining_years,can_breakthrough,block_reason,breakthrough_chance_bp,
              breakthrough_material,breakthrough_material_name,breakthrough_material_owned,
              breakthrough_days,retreat_days_requested,retreat_active,has_technique,technique_name,
              technique_grade_label,technique_max_realm_label,technique_can_major},
  spirit_stones[4], techniques[{id,name,desc,grade_label,required_realm_label,max_realm_label,
              rate_multiplier_bp,requires_element,learned,active,can_learn,block_reason,
              combat_summary}],
  active_technique, active_technique_name,
  attributes{constitution,comprehension,luck,spirit_sense,charisma},
  hp, max_hp, mp, max_mp, shield, max_shield, attack, defense, crit_bp, move_speed,
  copper, karma, sin, pos{x,y}, facing{x,y}, aim{x,y},
  dead, meditating, defending, casting:null|{skill,name,remaining_ticks},
  statuses:[{kind,label,remaining_ticks}]
},
entities:[{id, kind:"enemy"|"npc"|"interactable", def_id, name, pos, radius, hp, max_hp, state,
           is_boss, element, statuses[], telegraph:null|{kind:"circle"|"line",pos,radius,ticks_left},
           interact_kind, label, hidden, activity,
           mark:null|{element,label,remaining_ticks}}],
projectiles:[{id, owner, skill, pos, radius, element}],
drops:[{id, def_id, name, quantity, pos, rarity}],
skills:[{id, name, desc, hotkey, mana_cost, cooldown_ticks, cooldown_remaining, ready, element}],
inventory:[{instance_id, def_id, name, desc, kind:"equipment"|"consumable"|"material"|"manual",
            slot, slot_label, rarity, quantity, equipped,
            bonuses{attack,defense,max_hp,max_mp,move_speed,crit_bp}, use_text, value, teaches}],
equipment:[{slot,label,item:null|InventoryItem}],
quests:[{id,name,desc,state:"available"|"active"|"completed"|"claimed",
         objectives:[{text,current,target,done}],reward_text,can_accept,can_claim}],
interact:null|{kind,target,label,prompt},
flags:{in_combat,near_board,boss_alive},
npcs:[{def_id,name,activity,greeting,topics:[{id,label,done,available,hint}]}]
```

- 坐标：世界子单位（`TILE_UNITS=1000` 为一格，1 格 = 32 像素 → 屏幕像素 = 子单位 × 32 / 1000）。
- `statuses[].kind`：`poison`（中毒）、`burn`（灼烧）、`chill`（寒滞，敌方移速 ×0.65）。`mark` 仅存活敌人可能非空；元素 id：`metal/wood/water/fire/earth`。
- `techniques[].requires_element` 为单元素 id 或 null。`techniques[].combat_summary` 是 v0.5.0 新增的中文被动摘要（如 `灵力上限+20`、`气血上限+40 · 木系直接伤害+10% · 回春治疗+30%`，无加成时为 `无战斗加成`）。`active` 仅当功法 id 同时存在于已学列表与内容注册表时为 true；伪造或过期的 `active_technique` 不产生加成，视图与读档派生属性均按有效主修计算。`max_hp/max_mp/attack/defense` 已是包含主修被动的派生值。

### 3.1 v0.6.0 production 字段

```text
production{
  recipes:[{id,name,desc,station:"alchemy_furnace"|"forge",station_label,copper_cost,duration_ticks,
            inputs:[{item,name,qty,owned}],outputs:[{item,name,qty,owned}],
            has_materials,at_station,can_start,block_reason}],
  job:null|{recipe_id,name,station,station_label,started_tick,ready_tick,remaining_ticks,
            progress_bp:0..10000,ready,outputs:[{item,name,qty,owned}],at_station}
}
```
`has_materials` 含铜钱足够；`can_start` 还要求无其他任务且人在对应工位；错误码 `unknown_recipe/craft_busy/not_at_station/missing_materials/insufficient_copper/no_craft/craft_not_ready/craft_already_ready/inventory_full/refund_failed`。`SaveData.player.craft_job:null|{recipe_id,started_tick,ready_tick,ready}`，缺省 null。`craft_completed.delivered=false` 表示成品已完工但因满包暂存工位，等待 `claim_craft`。

### 3.2 v0.7.0 功法熟练度字段

`player.techniques[]` 新增：`proficiency:u64` 累计熟练点、`mastery_rank:0..4`、`mastery_label:"入门"|"小成"|"大成"|"圆满"|"化境"`、`mastery_next_threshold:u64|null`、`mastery_progress_bp:0..10000`、`mastery_bonus_bp`（10000/11000/12000/13000/15000）、`mastery_cost_discount`（0..4）；`combat_summary` 已按当前档位缩放。`skills[].mana_cost` 是主修熟练减免后的实际消耗。`technique_mastery_up{technique,name,rank,label}` 仅在跨入更高档位时发出；化境到顶不再发。`SaveData.player.technique_proficiency` 缺省 `{}`，读档忽略未习得/未知ID并封顶。

## 4. MapView

`{"id","name","width","height","tile_size_px":32,"tiles":["行字符串…"],"legend":{"字符":{"kind":"…","blocked":bool}}}`；图块 kind 含 `grass/dark_grass/path/water/tree/rock/wall/floor/bridge` 与 M4 新增 `flower/stone_floor/wood_floor/rug/roof/fence/well/bed/table/chair/cabinet/bookshelf/stove/barrel/crate/pot/window/counter/herbs`。

## 5. DomainEvent（drain_events）

统一字段 `event_id, tick, world_minute, kind`，按 `kind` 附带：
- `damage{source,target,amount,absorbed,crit,element}`（target=1 是玩家；amount 为实际掉血，absorbed 为护盾吸收；连携增伤已计入 amount）
- `heal{target,amount}`、`shield_broken{target}`、`status_applied{target,status}`
- `beam_fired{caster,skill,from,to,width,element}`（M2：剑气瞬发轨迹，from/to 为世界子单位坐标，width 为半宽）
- `element_reaction{target,previous,incoming,reaction,bonus_damage,mana_restored,interrupted}`（M2：`reaction` 为 `resonance|overcome`；bonus_damage 为连携额外伤害，mana_restored 为实际回灵，interrupted 表示是否成功打断非首领）
- `death{entity,def_id,name,is_boss}`、`loot_dropped{drop,item,name,quantity,pos}`、`copper_gained{amount,total}`
- `item_picked{item,name,quantity}`、`item_equipped{slot,item,name}`、`item_unequipped{slot}`、`item_used{item,name}`
- `skill_cast{caster,skill,name}`、`boss_phase{entity,phase}`、`telegraph{entity,shape,pos,radius,ticks}`（shape: circle|line|explosion）
- `quest_accepted/quest_completed/quest_claimed{quest,name[,reward]}`、`karma_gained{amount,reason,total}`、`sin_gained{…}`
- `map_changed{map,name}`、`interacted{target_kind,target,text}`（target_kind: bounty_board|portal|door|sign|npc）
- `dialogue{npc,name,topic,text}`、`technique_learned{technique,name}`、`technique_set{technique,name}`
- `realm_advanced{from,to}`、`breakthrough_failed{from,to,points_lost,lifespan_lost_years}`、`retreat_finished{days_done,days_requested,reason}`、`lifespan_warning{remaining_years}`
- `player_died{reason}`、`player_respawned{map}`
- `toast{text,level}`（info|good|warn）、`error{code,message}`

## 6. 存档目录

`slots/slot_<1..3>/manifest.json`、`manifest.prev.json`、`generations/<gen>/world.json`。三槽固定；保留最近 2 代；最新代损坏自动回退上一代并在 `load_game` 返回 `used_fallback=true`；`save_schema=3`，读档校验 `content_digest`。灵印/寒滞/冷却/施法进度等瞬时战斗状态不持久化。

## 7. 输入约定（v0.5.0）

WASD 移动；鼠标瞄准；左键普攻；右键格挡；Q 青元剑气；E 赤炎火球；V 玄水寒潮；T 庚金剑气；X 回春诀；R 灵盾术；F/Space 遁术；G 交互；Z 打坐；B 道法图鉴；I 行囊/装备/功法；M 悬赏；K 存读档；C 修炼；Esc 关闭/暂停。暂停菜单冻结模拟；其他面板打开时世界继续、角色输入被屏蔽。

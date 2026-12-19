# 桥接协议（dhx-godot ↔ Godot）

版本 0.1.0。所有方法在 GDScript 中通过 `GameSession`（GDExtension 注册类）调用；入参与返回值均为 JSON 字符串（Godot 解析后所有数字是 float，整数请用 `int()` 转换）。

权威定义以源码为准：
- 方法签名：`crates/dhx-godot/src/lib.rs`
- 视图结构：`crates/dhx-model/src/view.rs`、`crates/dhx-model/src/save.rs`（Calendar/QuestState）
- 命令枚举：`crates/dhx-model/src/command.rs`
- 事件枚举：`crates/dhx-model/src/event.rs`

## 1. 会话方法

| 方法 | 说明 | 返回 |
|---|---|---|
| `version()` | 桥接版本字符串 | `"0.1.0"` |
| `setup(data_dir, saves_root)` | 加载内容定义（`res://data`）并记住存档目录（`user://saves`）；每个会话调用一次 | `{"ok":true,"digest":"…","report":{skills,items,enemies,quests,maps}}` 或 `{"ok":false,"error":{"code","message"}}` |
| `creation_options()` | 建角选项（出身列表与属性范围） | `{"origins":[{"id","label","desc","copper"}],"attribute_min":1,"attribute_max":100,"attribute_base":50,"creation_pool":10,"age_min":16,"age_max":30}` |
| `new_game(seed:int, profile_json)` | 新建游戏 | `{"ok":true,"view":ViewSnapshot}` 或 error |
| `load_game(slot:int)` | 读取 1–3 号槽 | `{"ok":true,"view":…,"used_fallback":bool,"generation":int}` 或 error |
| `enqueue_command(cmd_json)` | 入队一条命令（下一 tick 校验执行） | `{"ok":true}` 或 error |
| `step(delta:float)` | 推进模拟；单次最多 0.25s（15 tick），固定 60Hz 累积 | 本次执行的 tick 数（int） |
| `get_view()` | 只读视图快照 | ViewSnapshot JSON（无游戏时 `{}`） |
| `get_map()` | 当前地图地形（切图后重新获取） | MapView JSON |
| `drain_events(max:int)` | 取出最多 max 条领域事件 | `[DomainEvent…]` |
| `request_save(slot:int)` | 原子保存到槽位 | `{"ok":true,"slot","generation","hash","payload_len"}` 或 error |
| `list_slots()` | 三槽元数据 | `[{"slot","exists","corrupt","manifest":null\|{…"summary":{player_name,realm_label,map_name,calendar_text,karma,copper,tick},"generation","tick","updated_at_unix"…}}]` |
| `inspect_slot(slot:int)` | 校验单槽负载 | `{"ok":true,"inspect":{"slot","manifest","generations","payload_verified"}}` 或 error |
| `is_loaded()` | 是否有活动会话 | bool |
| `state_hash()` | 权威状态哈希 | String |
| `shutdown()` | 丢弃当前会话 | void |

错误对象统一为 `{"ok":false,"error":{"code":"…","message":"…"}}`，`message` 可直接展示给玩家。

## 2. 命令（cmd_json）

```json
{"type":"move","dx":-1,"dy":0}
{"type":"aim","dx":320,"dy":-180}
{"type":"cast","skill":"skill.sword.qingyuan"}
{"type":"defend","on":true}
{"type":"interact"}
{"type":"pickup","drop":100050}
{"type":"equip","item":1}
{"type":"unequip","slot":"main_weapon"}
{"type":"use_item","item":1}
{"type":"accept_quest","quest":"quest.shidengdu.wolf_king"}
{"type":"claim_quest","quest":"quest.shidengdu.wolf_king"}
{"type":"meditate","on":true}
```

- `move` 是“按住”语义：持续生效直到下一次 `move`（松开时发 `dx=0,dy=0`）。
- `aim` 是瞄准方向向量（任意长度，内部归一化），决定施法朝向；鼠标位置换算：`aim = 鼠标世界坐标 - 玩家世界坐标`。
- `defend` 按住为 `on=true`，松开 `on=false`；格挡时不能施法。
- `equip` / `use_item` 的 `item` 是 `inventory[].instance_id`。
- `cast` 的 `skill` 取自 `view.skills[].id`：`skill.attack.basic`(LMB)、`skill.sword.qingyuan`(Q)、`skill.fire.fireball`(E)、`skill.support.spirit_shield`(R)、`skill.movement.dun`(F / Space)。
- 校验失败不会中断游戏，而是产生 `error` 事件（`code` 如 `on_cooldown`、`insufficient_mana`、`busy`、`not_near_board`、`inventory_full`），UI 可提示。

## 3. ViewSnapshot 字段

```
revision, tick, map, map_name,
calendar{year,month,day,hour,minute}, calendar_text,
player{
  id, name, origin, origin_label, age, spiritual_root{kind,element|first,second}, spiritual_root_label,
  realm, realm_label, attributes{constitution,comprehension,luck,spirit_sense,charisma},
  hp, max_hp, mp, max_mp, shield, max_shield, attack, defense, crit_bp, move_speed,
  copper, karma, sin, pos{x,y}, facing{x,y}, aim{x,y},
  dead, meditating, defending, casting:null|{skill,name,remaining_ticks}, statuses:[{kind,label,remaining_ticks}]
},
entities:[{id, kind:"enemy"|"npc"|"interactable", def_id, name, pos, radius, hp, max_hp, state,
           is_boss, element, statuses[], telegraph:null|{kind:"circle"|"line", pos, radius, ticks_left},
           interact_kind, label, hidden}],
projectiles:[{id, owner, skill, pos, radius, element}],
drops:[{id, def_id, name, quantity, pos, rarity}],
skills:[{id, name, desc, hotkey, mana_cost, cooldown_ticks, cooldown_remaining, ready, element}],
inventory:[{instance_id, def_id, name, desc, kind:"equipment"|"consumable"|"material", slot, slot_label, rarity,
            quantity, equipped, bonuses{attack,defense,max_hp,max_mp,move_speed,crit_bp}, use_text, value}],
equipment:[{slot, label, item:null|InventoryItem}],
quests:[{id, name, desc, state:"available"|"active"|"completed"|"claimed",
         objectives:[{text,current,target,done}], reward_text, can_accept, can_claim}],
interact:null|{kind:"bounty_board"|"portal"|"npc", target, label, prompt},
flags:{in_combat, near_board, boss_alive}
```

坐标：世界子单位（`TILE_UNITS = 1000` 为 1 格，1 格 = 32 像素 → 屏幕像素 = 子单位 × 32 / 1000）。玩家半径 300，敌人数百。

## 4. MapView

`{"id","name","width","height","tile_size_px":32,"tiles":["行字符串…"],"legend":{"字符":{"kind":"grass|dark_grass|path|water|tree|rock|wall|floor|bridge","blocked":bool}}}`

## 5. DomainEvent（drain_events）

统一字段 `event_id, tick, world_minute, kind`，按 `kind` 附带：
- `damage{source,target,amount,absorbed,crit,element}`（target=1 是玩家；amount 为实际掉血，absorbed 为护盾吸收）
- `heal{target,amount}`、`shield_broken{target}`、`status_applied{target,status}`
- `death{entity,def_id,name,is_boss}`、`loot_dropped{drop,item,name,quantity,pos}`、`copper_gained{amount,total}`
- `item_picked{item,name,quantity}`、`item_equipped{slot,item,name}`、`item_unequipped{slot}`、`item_used{item,name}`
- `skill_cast{caster,skill,name}`、`boss_phase{entity,phase}`、`telegraph{entity,shape,pos,radius,ticks}`（shape: circle|line|explosion）
- `quest_accepted/quest_completed/quest_claimed{quest,name[,reward]}`、`karma_gained{amount,reason,total}`、`sin_gained{…}`
- `map_changed{map,name}`、`interacted{target_kind,target,text}`（target_kind: bounty_board|portal|npc）
- `player_died{reason}`、`player_respawned{map}`
- `toast{text,level}`（level: info|good|warn）、`error{code,message}`

## 6. 存档目录（user://saves）

`slots/slot_<1..3>/manifest.json`、`manifest.prev.json`、`generations/<gen>/world.json`。三槽固定；保留最近 2 代；最新代损坏时自动回退上一代并在 `load_game` 结果中 `used_fallback=true`。

## 7. 输入约定（M1）

WASD 移动；鼠标瞄准；左键普攻；右键格挡；Q/E/R/F 神通；Space 遁术；G 交互；Z 打坐；I 背包/装备；M 悬赏；K 存读档；Esc 暂停/关闭面板。暂停菜单冻结模拟（停止调用 `step`）。

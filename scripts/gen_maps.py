#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Generate data/maps.toml (v0.10.0): enlarged 石灯渡 village + enterable house
interiors + enlarged 黑风林 forest, with NPC routines/topics and validation."""
import io, sys
from collections import deque

sys.stdout = io.TextIOWrapper(sys.stdout.buffer, encoding='utf-8')

LEGEND = {
    '.': 'grass', ',': 'dark_grass', ':': 'path', '~': 'water', 'T': 'tree', 'R': 'rock',
    '#': 'wall', '_': 'floor', '=': 'bridge',
    'f': 'flower', 's': 'stone_floor', 'w': 'wood_floor', 'u': 'rug', 'o': 'roof',
    'n': 'fence', 'W': 'well', 'B': 'bed', 'A': 'table', 'C': 'chair', 'K': 'cabinet',
    'S': 'bookshelf', 'O': 'stove', 'b': 'barrel', 'x': 'crate', 'p': 'pot', 'V': 'window',
    'H': 'counter', 'h': 'herbs',
}
WALKABLE = set('.,:_=fswuh')
BLOCKED = set(k for k in LEGEND if k not in WALKABLE)


def new_grid(w, h, fill):
    return [[fill] * w for _ in range(h)]


def fill_rect(g, x0, y0, x1, y1, ch):
    for y in range(y0, y1 + 1):
        for x in range(x0, x1 + 1):
            g[y][x] = ch


def house_shell(g, x0, y0, x1, y1):
    """Exterior house: roof on top half, wall on bottom half, small windows."""
    fill_rect(g, x0, y0, x1, y1, '#')
    roof_rows = max(1, (y1 - y0 + 1) // 2)
    fill_rect(g, x0, y0, x1, y0 + roof_rows - 1, 'o')
    # two windows on the wall row
    wy = y1
    if wy > y0 + roof_rows:
        g[wy][x0 + 1] = 'V'
        g[wy][x1 - 1] = 'V'


def check(g, w, h, spawn, positions, name):
    assert g[spawn[1]][spawn[0]] in WALKABLE, (name, 'spawn blocked', spawn, g[spawn[1]][spawn[0]])
    seen = [[False] * w for _ in range(h)]
    q = deque([spawn]); seen[spawn[1]][spawn[0]] = True
    while q:
        x, y = q.popleft()
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nx, ny = x + dx, y + dy
            if 0 <= nx < w and 0 <= ny < h and not seen[ny][nx] and g[ny][nx] in WALKABLE:
                seen[ny][nx] = True; q.append((nx, ny))
    for label, (x, y) in positions:
        assert 0 <= x < w and 0 <= y < h, (name, label, 'oob', x, y)
        assert g[y][x] in WALKABLE, (name, label, 'blocked', (x, y), g[y][x])
        assert seen[y][x], (name, label, 'unreachable', (x, y))


# =====================================================================
# map.shidengdu — 石灯渡（72×52）
# =====================================================================
W, H = 72, 52
g = new_grid(W, H, '.')
for x in range(W):
    g[0][x] = 'T'; g[H - 1][x] = 'T'
for y in range(H):
    g[y][0] = 'T'; g[y][W - 1] = 'T'

# river east + bridge
for y in range(1, H - 1):
    for x in range(62, 65):
        g[y][x] = '~'
for y in (25, 26):
    for x in range(62, 65):
        g[y][x] = '='

# plaza (stone floor)
fill_rect(g, 30, 21, 42, 30, 's')

# main roads (y=25,26) across village to bridge; east bank to portal
for x in range(1, 62):
    g[25][x] = ':'; g[26][x] = ':'
for x in range(65, 70):
    g[25][x] = ':'; g[26][x] = ':'
# vertical road x=36,37
for y in range(4, 48):
    g[y][36] = ':'; g[y][37] = ':'
# connectors to house doors
for x in range(17, 37):
    g[13][x] = ':'
for x in range(30, 37):
    g[12][x] = ':'
for x in range(37, 49):
    g[15][x] = ':'
for x in range(17, 37):
    g[41][x] = ':'
for x in range(37, 51):
    g[42][x] = ':'

# houses (exterior shells) — doors are interactable entities on the path tile below
HOUSES = [
    (13, 6, 21, 12),   # 村长家, door (17,13)
    (27, 6, 34, 11),   # 岑婆婆家, door (30,12)
    (44, 8, 52, 14),   # 铁匠铺, door (48,15)
    (13, 34, 21, 40),  # 药铺, door (17,41)
    (46, 34, 54, 41),  # 客栈, door (50,42)
]
for (x0, y0, x1, y1) in HOUSES:
    house_shell(g, x0, y0, x1, y1)

# farm with fence + herbs
fill_rect(g, 3, 16, 12, 24, '.')
for x in range(3, 13):
    g[16][x] = 'n'; g[24][x] = 'n'
for y in range(16, 25):
    g[y][3] = 'n'; g[y][12] = 'n'
g[20][3] = ':'; g[20][12] = ':'
fill_rect(g, 5, 18, 10, 22, 'h')

# well + stones decoration near plaza
g[22][44] = 'W'
for (x, y) in [(41, 20), (45, 20), (42, 31), (44, 31)]:
    g[y][x] = 's'
# flowers patches
for (x, y) in [(18, 18), (19, 18), (18, 19), (26, 20), (27, 20), (25, 33), (26, 33), (44, 44), (45, 44),
               (55, 18), (56, 18), (55, 19), (58, 30), (59, 30), (24, 14), (25, 14), (8, 30), (9, 30),
               (25, 44), (26, 44), (22, 20), (23, 20), (60, 20), (60, 31)]:
    g[y][x] = 'f'

# scattered trees (avoid roads/plaza)
for (x, y) in [(4, 6), (8, 9), (24, 4), (26, 15), (40, 8), (41, 12), (57, 6), (58, 14), (60, 10),
               (60, 36), (58, 46), (44, 48), (20, 47), (6, 46), (4, 36), (24, 30), (25, 28), (48, 20),
               (55, 22), (5, 28), (28, 46), (56, 16), (10, 33), (47, 46)]:
    if g[y][x] == '.':
        g[y][x] = 'T'
# small pond
for (x, y) in [(56, 34), (57, 34), (56, 35), (57, 35), (58, 35)]:
    if g[y][x] == '.':
        g[y][x] = '~'

SPAWN_V = (36, 26)
NPCS_V = [
    {
        'id': 'npc.village_head', 'name': '村长·石伯', 'pos': (38, 23),
        'greeting': '石伯拄着榆木拐杖，浑浊的眼睛望向你：“后生，可是想求仙问道？”',
        'routine': [((38, 23), '在村口抽旱烟', 22), ((32, 27), '沿街巡视', 16), ((37, 32), '在井边歇脚', 14)],
        'topics': [
            {'id': 'yinqi', 'label': '请教引气入体之法', 'text': '“凡人若无灵根，终生不得其门。你既有灵根，便从《引气诀》入门吧。按 I 研习，去北面牌楼后的雾汀谷采灵草，再按 C 闭关炼化。”', 'once': True, 'give_item': 'item.manual_yinqi', 'give_qty': 1},
            {'id': 'rumor', 'label': '打听黑风林的传闻', 'text': '“黑风林深处那头狼王成了气候，夜里常来村口嚎叫。悬赏榜上那三十功德，正是为除它而设。”'},
            {'id': 'advice', 'label': '问问修炼的门道', 'text': '“坐上一年也只能调息。先学引气诀，拿灵草或回气丹闭关。炼气九层后，另寻能筑基的心法，再备一枚下品灵石稳住经脉。”'},
        ],
    },
    {
        'id': 'npc.cen_po', 'name': '岑婆婆', 'pos': (32, 24),
        'greeting': '岑婆婆坐在檐下搓着草绳：“小娃儿，又来听婆婆唠叨啦？”',
        'routine': [((32, 24), '在门口晒草药', 20), ((25, 27), '去邻家串门', 16)],
        'topics': [
            {'id': 'exchange', 'label': '用三株灵草换《焚天诀》', 'text': '“灵草三株，换你一卷《焚天诀》。此书性烈，需火灵根者方可修习。”', 'require_item': 'item.spirit_herb', 'require_qty': 3, 'give_item': 'item.manual_fentian', 'give_qty': 1, 'once': True},
            {'id': 'gm', 'label': '问问凡人如何修仙', 'text': '“这大荒之上，有灵根则可修。先学法、再引气、再筑基、结丹……一步一坎，寿元也随境界而长。若寿元耗尽，便是坐化。”'},
        ],
    },
    {
        'id': 'npc.blacksmith', 'name': '铁匠·老秦', 'pos': (49, 17),
        'greeting': '老秦抡着铁锤，火星四溅：“要打什么？哦，练家子？先打完这炉再说。”',
        'routine': [((49, 17), '在铁匠铺前锻打', 22), ((41, 27), '去市集买炭', 14)],
        'topics': [
            {'id': 'jingang', 'label': '请教炼体硬功', 'text': '“这是我年轻时得的《金刚诀》，专适合土行之体。拿去修吧，别浪费。”', 'once': True, 'give_item': 'item.manual_jingang', 'give_qty': 1},
            {'id': 'forge', 'label': '闲聊打铁', 'text': '“黑风林里的狼皮厚实，可制皮甲；等你打到了，尽管拿来。”'},
        ],
    },
    {
        'id': 'npc.herbalist', 'name': '药童·阿芷', 'pos': (22, 41),
        'greeting': '阿芷蹲在药圃里，抬头一笑：“北出村门去雾汀谷。北岸两派都收徒，带上灵草可换功。”',
        'routine': [((22, 41), '在药圃采药', 20), ((36, 37), '沿街送药', 14)],
        'topics': [
            {'id': 'potion', 'label': '讨要一贴金创药', 'text': '“呐，最后一贴金创药，省着用。”', 'once': True, 'give_item': 'item.potion_heal', 'give_qty': 1},
            {'id': 'herb', 'label': '问问灵草的用处', 'text': '“北边雾汀谷有几丛露叶草，采了别拔根。两株草加十铜在药铺炼一枚回气丹，闭关抵得上三株生草。”'},
        ],
    },
    {
        'id': 'npc.peddler', 'name': '货郎·周', 'pos': (41, 27),
        'greeting': '货郎摇着拨浪鼓：“客官，看点什么？”',
        'routine': [((41, 27), '在集市叫卖', 20), ((34, 30), '去客栈送杂货', 12)],
        'topics': [
            {'id': 'market', 'label': '问问集市行情', 'text': '“狼皮、灵草都是有价的物件。等坊市开了，就能拿去做买卖。”'},
        ],
    },
    {
        'id': 'npc.child', 'name': '孩童·小满', 'pos': (39, 29),
        'greeting': '小满跑过你身边：“大侠大侠，你要去打大灰狼吗？”',
        'routine': [((39, 29), '在广场追逐嬉戏', 10), ((33, 22), '绕着石灯跑', 10), ((46, 27), '去看石桥', 10)],
        'topics': [
            {'id': 'chatter', 'label': '听小满说村里的事', 'text': '“岑婆婆家就在北边，村长家在西北边！每户人家的门都能推开进去哦！”'},
        ],
    },
    {
        'id': 'npc.woodcutter', 'name': '樵夫·陈', 'pos': (8, 26),
        'greeting': '樵夫把一捆柴靠在树边，抹了把汗：“歇口气。”',
        'routine': [((8, 26), '在山脚劈柴', 20), ((30, 26), '挑柴去集市', 14)],
        'topics': [
            {'id': 'forest', 'label': '问问黑风林的路', 'text': '“过了东边石桥便是黑风林。林子深处有狼王，也有灵脉；中段北侧有赤焰妖狐，南侧乱石间有玄铁残傀，寻常人可别招惹。”'},
        ],
    },
]

INTERACTABLES_V = [
    {'id': 'portal.shidengdu.wuting', 'kind': 'portal', 'label': '北行 · 雾汀谷采药', 'pos': (36, 17), 'target_map': 'map.wuting', 'target_pos': (18, 24)},
    {'id': 'gather.village', 'kind': 'gather', 'label': '药圃灵草', 'pos': (8, 20), 'harvest': ('item.spirit_herb', 2, 360)},
    {'id': 'board.shidengdu.bounty', 'kind': 'bounty_board', 'label': '悬赏板', 'pos': (40, 22), 'text': '石灯渡悬赏板，墨迹未干的榜文在风里轻响。'},
    {'id': 'sign.shidengdu', 'kind': 'sign', 'label': '石灯渡·村口石碑', 'pos': (38, 21), 'text': '石碑上刻着：“北上雾汀谷采药，东渡黑风林除妖，西南药铺可开炉炼丹。”'},
    {'id': 'door.village_head', 'kind': 'door', 'label': '村长家', 'pos': (17, 13), 'target_map': 'map.interior.head', 'target_pos': (8, 8), 'text': '推门进入村长家。'},
    {'id': 'door.cen_po', 'kind': 'door', 'label': '岑婆婆家', 'pos': (30, 12), 'target_map': 'map.interior.cenpo', 'target_pos': (6, 8), 'text': '推门进入岑婆婆家。'},
    {'id': 'door.forge', 'kind': 'door', 'label': '铁匠铺', 'pos': (48, 15), 'target_map': 'map.interior.forge', 'target_pos': (8, 8), 'text': '推门进入铁匠铺。'},
    {'id': 'door.herb', 'kind': 'door', 'label': '药铺', 'pos': (17, 41), 'target_map': 'map.interior.herb', 'target_pos': (8, 8), 'text': '推门进入药铺。'},
    {'id': 'door.inn', 'kind': 'door', 'label': '石灯客栈', 'pos': (50, 42), 'target_map': 'map.interior.inn', 'target_pos': (10, 10), 'text': '推门进入石灯客栈。'},
    {'id': 'portal.shidengdu.heifenglin', 'kind': 'portal', 'label': '通往黑风林', 'pos': (68, 25), 'target_map': 'map.heifenglin', 'target_pos': (3, 30), 'text': '渡过石桥，便是黑风林。'},
]

positions_v = [('npc', n['pos']) for n in NPCS_V]
for n in NPCS_V:
    for (p, _a, _d) in n['routine']:
        positions_v.append(('routine:' + n['id'], p))
positions_v += [('it', it['pos']) for it in INTERACTABLES_V]
check(g, W, H, SPAWN_V, positions_v, 'shidengdu')
rows_v = [''.join(r) for r in g]


# =====================================================================
# interiors
# =====================================================================
def make_interior(w, h, furniture, entry, name, check_positions=()):
    """Border walls + wood floor; furniture is list of (x0,y0,x1,y1,char)."""
    gg = new_grid(w, h, 'w')
    for x in range(w):
        gg[0][x] = '#'; gg[h - 1][x] = '#'
    for y in range(h):
        gg[y][0] = '#'; gg[y][w - 1] = '#'
    for (x0, y0, x1, y1, ch) in furniture:
        fill_rect(gg, x0, y0, x1, y1, ch)
    check(gg, w, h, entry, [('entry', entry)] + [('pos%d' % i, p) for i, p in enumerate(check_positions)], name)
    return gg


# 村长家 16x10
head = make_interior(16, 10, [
    (2, 1, 3, 2, 'B'), (5, 1, 6, 1, 'K'), (8, 1, 10, 1, 'S'), (12, 1, 13, 2, 'O'),
    (3, 5, 4, 5, 'u'), (6, 5, 7, 6, 'A'), (6, 7, 7, 8, 'u'), (10, 6, 10, 7, 'C'),
    (2, 2, 2, 2, 'w'), (12, 7, 12, 7, 'p'), (14, 4, 14, 4, 'p'),
], (8, 8), 'interior.head', [(12, 8)])
rows_head = [''.join(r) for r in head]

# 岑婆婆家 14x10
cenpo = make_interior(14, 10, [
    (2, 1, 3, 2, 'B'), (5, 1, 7, 1, 'S'), (9, 1, 9, 2, 'K'), (11, 1, 11, 2, 'O'),
    (3, 5, 4, 6, 'A'), (5, 6, 5, 7, 'C'), (8, 6, 9, 6, 'h'), (2, 7, 2, 7, 'p'),
    (10, 5, 10, 5, 'p'),
], (6, 8), 'interior.cenpo', [(11, 7)])
rows_cenpo = [''.join(r) for r in cenpo]

# 铁匠铺 16x10
forge = make_interior(16, 10, [
    (2, 1, 3, 2, 'O'), (5, 1, 5, 3, 'O'), (8, 1, 9, 2, 'w'), (11, 1, 12, 2, 'K'),
    (13, 1, 14, 1, 'b'), (13, 4, 13, 5, 'b'), (2, 5, 3, 6, 'A'), (5, 5, 5, 6, 'C'),
    (10, 6, 11, 6, 'x'), (2, 8, 2, 8, 'x'), (13, 8, 13, 8, 'p'),
], (8, 8), 'interior.forge', [(9, 7), (12, 7)])
rows_forge = [''.join(r) for r in forge]

# 药铺 16x10
herb = make_interior(16, 10, [
    (2, 1, 4, 1, 'S'), (6, 1, 7, 1, 'K'), (9, 1, 9, 2, 'O'), (11, 1, 12, 2, 'h'),
    (2, 5, 3, 6, 'A'), (4, 6, 4, 7, 'C'), (7, 5, 8, 5, 'u'), (12, 6, 13, 7, 'h'),
    (14, 4, 14, 4, 'p'), (2, 8, 2, 8, 'p'),
], (8, 8), 'interior.herb', [(12, 8), (6, 8)])
rows_herb = [''.join(r) for r in herb]

# 石灯客栈 20x12
inn = make_interior(20, 12, [
    (6, 2, 11, 2, 'H'), (5, 1, 5, 2, 'H'), (12, 1, 12, 2, 'b'), (13, 1, 13, 2, 'b'),
    (2, 1, 3, 1, 'S'), (16, 1, 17, 2, 'O'), (18, 1, 18, 2, 'K'),
    (4, 6, 5, 6, 'A'), (4, 7, 5, 7, 'A'), (3, 6, 3, 7, 'C'), (6, 6, 6, 7, 'C'),
    (14, 6, 15, 6, 'A'), (14, 7, 15, 7, 'A'), (13, 6, 13, 7, 'C'), (16, 6, 16, 7, 'C'),
    (9, 8, 10, 8, 'u'), (17, 9, 17, 9, 'x'), (2, 9, 2, 9, 'p'), (7, 4, 8, 4, 'u'),
], (10, 10), 'interior.inn', [(8, 4), (3, 8), (16, 8)])
rows_inn = [''.join(r) for r in inn]


# =====================================================================
# map.heifenglin — 黑风林（84×60）
# =====================================================================
W2, H2 = 84, 60
g2 = new_grid(W2, H2, 'T')
fill_rect(g2, 1, 27, 7, 33, ',')
fill_rect(g2, 7, 29, 22, 31, ',')
fill_rect(g2, 22, 22, 36, 40, ',')
fill_rect(g2, 36, 29, 41, 31, ',')
fill_rect(g2, 41, 16, 58, 44, ',')
fill_rect(g2, 58, 28, 65, 31, ',')
fill_rect(g2, 65, 18, 82, 44, ',')
for x in range(W2):
    g2[0][x] = 'T'; g2[H2 - 1][x] = 'T'
for y in range(H2):
    g2[y][0] = 'T'; g2[y][W2 - 1] = 'T'
rocks = [(47, 20), (52, 38), (44, 36), (30, 25), (34, 38), (72, 22), (79, 38), (70, 41), (25, 36), (55, 22)]
for (x, y) in rocks:
    g2[y][x] = 'R'
for (x, y) in [(26, 24), (27, 24), (33, 30), (45, 18), (46, 18), (56, 32), (69, 25), (70, 25), (74, 40), (12, 30)]:
    g2[y][x] = 'f'

SPAWN_F = (3, 30)
ENEMIES_F = [
    # 入口段（石桥东侧）
    (1001, 'enemy.wolf', (12, 30)),
    (1002, 'enemy.wolf', (18, 29)),
    (1003, 'enemy.wolf', (24, 31)),
    # 林间空地
    (1004, 'enemy.vine', (28, 26)),
    (1005, 'enemy.wolf', (31, 34)),
    (1006, 'enemy.shade', (35, 30)),
    # 中段
    (1007, 'enemy.wolf', (42, 30)),
    (1008, 'enemy.vine', (46, 24)),
    (1009, 'enemy.wolf', (50, 34)),
    (1010, 'enemy.shade', (54, 30)),
    # 后段
    (1011, 'enemy.wolf', (62, 30)),
    (1012, 'enemy.vine', (68, 34)),
    (1013, 'enemy.wolf', (72, 26)),
    (1014, 'enemy.shade', (74, 36)),
    # 五行异兽（可选支路）：北侧火行赤焰妖狐、南侧金行玄铁残傀
    (1015, 'enemy.ember_fox', (52, 18)),
    (1016, 'enemy.iron_golem', (46, 41)),
    # 首领
    (2001, 'enemy.boss.wolf_king', (76, 31)),
]
INTERACTABLES_F = [
    {'id': 'gather.vein', 'kind': 'gather', 'label': '古脉灵晶', 'pos': (50, 27), 'harvest': ('item.spirit_stone', 3, 1440)},
    {'id': 'portal.heifenglin.shidengdu', 'kind': 'portal', 'label': '返回石灯渡', 'pos': (2, 30), 'target_map': 'map.shidengdu', 'target_pos': (68, 26), 'text': '沿来路返回石灯渡。'},
]
positions_f = [(it['id'], it['pos']) for it in INTERACTABLES_F] + [(str(i), p) for i, _, p in ENEMIES_F]
check(g2, W2, H2, SPAWN_F, positions_f, 'heifenglin')
rows_f = [''.join(r) for r in g2]

# =====================================================================
# TOML output
# =====================================================================
def tq(s):
    return chr(34) + s.replace(chr(92), chr(92)*2).replace(chr(34), chr(92) + chr(34)) + chr(34)


out = ['schema_version = 1', '']


def legend_block():
    out.append('[maps.legend]')
    for k, v in LEGEND.items():
        out.append('%s = %s' % (tq(k), tq(v)))


def emit_map(mid, name, desc, rows, spawn, npcs=None, interactables=None, enemies=None, w=None, h=None):
    out.append('[[maps]]')
    out.append('id = %s' % tq(mid))
    out.append('name = %s' % tq(name))
    out.append('desc = %s' % tq(desc))
    out.append('width = %d' % len(rows[0]))
    out.append('height = %d' % len(rows))
    out.append('tile_size_px = 32')
    out.append('tiles = [')
    for r in rows:
        out.append('  %s,' % tq(r))
    out.append(']')
    out.append('spawn = [%d, %d]' % (spawn[0], spawn[1]))
    legend_block()
    for n in (npcs or []):
        out.append('[[maps.npcs]]')
        out.append('id = %s' % tq(n['id']))
        out.append('name = %s' % tq(n['name']))
        out.append('pos = [%d, %d]' % n['pos'])
        out.append('greeting = %s' % tq(n.get('greeting', '')))
        for (p, act, dur) in n.get('routine', []):
            out.append('[[maps.npcs.routine]]')
            out.append('pos = [%d, %d]' % p)
            out.append('activity = %s' % tq(act))
            out.append('duration_secs = %d' % dur)
        for tp in n.get('topics', []):
            out.append('[[maps.npcs.topics]]')
            out.append('id = %s' % tq(tp['id']))
            out.append('label = %s' % tq(tp['label']))
            out.append('text = %s' % tq(tp['text']))
            if tp.get('once'):
                out.append('once = true')
            if tp.get('require_item'):
                out.append('require_item = %s' % tq(tp['require_item']))
                out.append('require_qty = %d' % tp.get('require_qty', 1))
            if tp.get('give_item'):
                out.append('give_item = %s' % tq(tp['give_item']))
                out.append('give_qty = %d' % tp.get('give_qty', 1))
    for it in (interactables or []):
        out.append('[[maps.interactables]]')
        out.append('id = %s' % tq(it['id']))
        out.append('kind = %s' % tq(it['kind']))
        out.append('label = %s' % tq(it['label']))
        out.append('pos = [%d, %d]' % it['pos'])
        if it.get('harvest'):
            item, qty, minutes = it['harvest']
            out.append('harvest = { item = %s, qty = %d, regrow_minutes = %d }' % (tq(item), qty, minutes))
        if it.get('target_map'):
            out.append('target_map = %s' % tq(it['target_map']))
        if it.get('target_pos'):
            out.append('target_pos = [%d, %d]' % it['target_pos'])
        if it.get('text'):
            out.append('text = %s' % tq(it['text']))
    for (eid, enemy, pos) in (enemies or []):
        out.append('[[maps.enemies]]')
        out.append('id = %d' % eid)
        out.append('enemy = %s' % tq(enemy))
        out.append('pos = [%d, %d]' % pos)
    out.append('')


INTERACTABLES_HEAD = [
    {'id': 'door.head.exit', 'kind': 'door', 'label': '出门', 'pos': (8, 8), 'target_map': 'map.shidengdu', 'target_pos': (17, 14), 'text': '推门回到石灯渡。'},
    {'id': 'shelf.head.books', 'kind': 'sign', 'label': '书架', 'pos': (5, 2), 'text': '书架上摆着《石灯渡村志》《农桑辑要》与几卷泛黄的手抄本。'},
]
INTERACTABLES_CENPO = [
    {'id': 'door.cenpo.exit', 'kind': 'door', 'label': '出门', 'pos': (6, 8), 'target_map': 'map.shidengdu', 'target_pos': (30, 13), 'text': '推门回到石灯渡。'},
    {'id': 'herb.cenpo.table', 'kind': 'sign', 'label': '药篓', 'pos': (8, 6), 'text': '药篓里晒着半干的灵草与几味叫不出名字的草药。'},
]
INTERACTABLES_FORGE = [
    {'id': 'door.forge.exit', 'kind': 'door', 'label': '出门', 'pos': (8, 8), 'target_map': 'map.shidengdu', 'target_pos': (48, 16), 'text': '推门回到石灯渡。'},
    {'id': 'anvil.forge', 'kind': 'forge', 'label': '锻炉', 'pos': (9, 7), 'text': '炉火正旺。可在此炼制赤羽法衣与傀心玄甲；开工后材料与铜钱由炉台托管。'},
]
INTERACTABLES_HERB = [
    {'id': 'door.herb.exit', 'kind': 'door', 'label': '出门', 'pos': (8, 8), 'target_map': 'map.shidengdu', 'target_pos': (17, 42), 'text': '推门回到石灯渡。'},
    {'id': 'cabinet.herb', 'kind': 'alchemy_furnace', 'label': '丹炉', 'pos': (6, 2), 'text': '药柜旁立着一座青铜丹炉。可炼制金创药、回气丹与赤羽回元丹；开工后材料与铜钱由丹炉托管。'},
]
INTERACTABLES_INN = [
    {'id': 'door.inn.exit', 'kind': 'door', 'label': '出门', 'pos': (10, 10), 'target_map': 'map.shidengdu', 'target_pos': (50, 43), 'text': '推门回到石灯渡。'},
    {'id': 'counter.inn', 'kind': 'sign', 'label': '柜台', 'pos': (8, 3), 'text': '柜台后挂着客栈的菜牌与住店价目。'},
]

NPCS_INN = [{
    'id': 'npc.innkeeper', 'name': '掌柜·柳三娘', 'pos': (8, 4),
    'greeting': '柳三娘拨着算盘：“住店还是打尖？这镇上过往的散修，多半都在我这儿落脚。”',
    'routine': [((8, 4), '在柜台后拨算盘', 24), ((6, 5), '招呼客人', 12), ((15, 5), '清点货架', 12)],
    'topics': [
        {'id': 'pil', 'label': '讨一丸回气丹', 'text': '“看你是生面孔，这丸回气丹算我请的。闯黑风林，灵力要紧。”', 'once': True, 'give_item': 'item.potion_mana', 'give_qty': 1},
        {'id': 'rumor', 'label': '打听往来的散修', 'text': '“前些日子有散修路过，说黑风林深处有古灵脉，灵气浓得化不开——可惜狼王盘踞着。”'},
    ],
}]

# 雾汀谷：南岸药畦、溪中石台、北岸四宗山门与散修遗迹。河面仅桥可过。
valley = new_grid(56, 40, '.')
for y in range(40):
    for x in range(56):
        k = (x * 13 + y * 17 + x * y) % 31
        if min(x, y, 55-x, 39-y) <= 1:
            valley[y][x] = 'R' if k < 12 else 'T'
        elif 10 + (x//6)%2 <= y <= 15 + (x//6)%2:
            valley[y][x] = '~'
        elif x in (10, 24, 42) or y == 20 and 4 <= x <= 50:
            valley[y][x] = ':'
        elif k < 4:
            valley[y][x] = 'f'
        elif k < 9 and (y < 16 or y > 24) and abs(x-28) > 3:
            valley[y][x] = 'T' if k % 2 else 'R'
        elif k < 13:
            valley[y][x] = ','
for x in (10, 24, 42):
    fill_rect(valley, x-1, 18, x+1, 22, '=')
# 北岸四宗山门道路
for x in (8, 20, 36, 48):
    fill_rect(valley, x-2, 3, x+2, 7, '#')
    fill_rect(valley, x-2, 8, x+2, 19, ':')
    valley[7][x] = 'f'
# 南岸药田与石台
for x in (6, 16, 30, 44):
    fill_rect(valley, x, 27, x+3, 32, 'h')
for x,y in [(28,12),(5,12),(51,12),(5,30),(51,30),(18,34),(38,34),(12,24),(44,24)]:
    valley[y][x] = 'f'
for x in (5, 51):
    fill_rect(valley, x-1, 10, x+1, 14, 's')
fill_rect(valley, 26, 10, 30, 14, 's')
VALLEY = [
    {'id': 'portal.wuting.home', 'kind': 'portal', 'label': '返回石灯渡', 'pos': (28, 35), 'target_map': 'map.shidengdu', 'target_pos': (36, 18)},
    {'id': 'gather.west', 'kind': 'gather', 'label': '溪畔灵草', 'pos': (8, 26), 'harvest': ('item.spirit_herb', 3, 360)},
    {'id': 'gather.south', 'kind': 'gather', 'label': '露叶灵草', 'pos': (18, 27), 'harvest': ('item.spirit_herb', 3, 360)},
    {'id': 'gather.east', 'kind': 'gather', 'label': '石隙灵草', 'pos': (44, 27), 'harvest': ('item.spirit_herb', 3, 360)},
    {'id': 'gather.quartz', 'kind': 'gather', 'label': '山泉灵晶', 'pos': (51, 12), 'harvest': ('item.spirit_stone', 1, 1440)},
    {'id': 'gather.north', 'kind': 'gather', 'label': '百年药丛', 'pos': (5, 12), 'harvest': ('item.spirit_herb', 5, 1440)},
    {'id': 'gather.grove', 'kind': 'gather', 'label': '南麓灵草坡', 'pos': (30, 31), 'harvest': ('item.spirit_herb', 4, 720)},
    {'id': 'gather.spring', 'kind': 'gather', 'label': '泉眼灵晶', 'pos': (28, 12), 'harvest': ('item.spirit_stone', 2, 1800)},
    {'id': 'stele.wuting', 'kind': 'sign', 'label': '散修遗刻', 'pos': (28, 8), 'text': '“四宗分治雾汀，灵脉之争从未停歇。我困在九层整整十二年，才知是心法走到了尽头。” 石壁下压着一页旧笺，画着溪心石台。'},
    {'id': 'altar.wuting', 'kind': 'sign', 'label': '洗髓台 · 灵气两倍', 'pos': (28, 12), 'text': '石台下的泉眼连着一条小灵脉。站在台上按 C，灵草与丹药在此炼化的修为翻倍。'},
]
SECT_PORTALS = [
    ('jianhe', 8, '青玄剑宗'),
    ('tiangong', 20, '天工阁'),
    ('bailu', 36, '百草灵谷'),
    ('wanshou', 48, '万兽山'),
]
for key, x, title in SECT_PORTALS:
    VALLEY.append(dict(id='portal.'+key, kind='portal', label='上山 · '+title,
                       pos=(x,8), target_map='map.'+key, target_pos=(22,28)))
    VALLEY.append(dict(id='sect.'+key, kind='sign', label=title+' · 接引弟子',
                       pos=(x+2,8), text='开山收徒，炼气以上可报名。'))
    valley[8][x] = ':'
check(valley, 56, 40, (28,35), [(it['id'], it['pos']) for it in VALLEY], 'wuting')
rows_valley = [''.join(row) for row in valley]

emit_map('map.shidengdu', '石灯渡', '凡人界东隅小村，临黑风林而居。屋舍可入，村民各有生计。', rows_v, SPAWN_V, NPCS_V, INTERACTABLES_V)
emit_map('map.interior.head', '村长家', '石伯的家，桌上摊着村中账册。', rows_head, (8, 8), [], INTERACTABLES_HEAD)
emit_map('map.interior.cenpo', '岑婆婆家', '草药味弥漫的小屋，窗台上晒着药材。', rows_cenpo, (6, 8), [], INTERACTABLES_CENPO)
emit_map('map.interior.forge', '铁匠铺', '炉火通红的铁匠铺，墙上挂满农具与兵器。', rows_forge, (8, 8), [], INTERACTABLES_FORGE)
emit_map('map.interior.herb', '药铺', '药柜林立，抽屉里分门别类码着药材。', rows_herb, (8, 8), [], INTERACTABLES_HERB)
emit_map('map.interior.inn', '石灯客栈', '村中唯一的客栈，南来北往的散修在此歇脚。', rows_inn, (10, 10), NPCS_INN, INTERACTABLES_INN)
emit_map('map.heifenglin', '黑风林', '妖兽盘踞的密林，越往深处妖气越重。深处有古灵脉，狼王盘踞在林东空地。', rows_f, SPAWN_F, [], INTERACTABLES_F, ENEMIES_F)

emit_map('map.wuting', '雾汀谷', '溪南采药，东滩取石，过桥寻访散修遗迹。', rows_valley, (18,24), [], VALLEY)

# 四座山门：各自有登阶道、藏经阁、资源点与风云榜。44×32，比旧山门更开阔。
SECT_THEMES = {
    'jianhe': ('青玄剑宗', '登剑坪，赴剑冢寻晶。', 'R', '剑冢灵晶', ('item.spirit_stone', 1, 2880)),
    'tiangong': ('天工阁', '循器坊，访炉火与机括。', 's', '器坊矿脉', ('item.spirit_stone', 1, 2160)),
    'bailu': ('百草灵谷', '过双桥药圃，入丹房药庐。', 'T', '丹房药圃', ('item.spirit_herb', 4, 1440)),
    'wanshou': ('万兽山', '穿兽栏与图腾石阵。', ',', '兽栏灵草', ('item.spirit_herb', 3, 1080)),
}
for key, (title, desc, base, gather_label, harvest) in SECT_THEMES.items():
    W3, H3 = 44, 32
    g = new_grid(W3, H3, base)
    for x in range(W3):
        g[0][x] = '#'; g[H3-1][x] = '#'
    for y in range(H3):
        g[y][0] = '#'; g[y][W3-1] = '#'
    fill_rect(g, 2, 2, W3-3, H3-3, '.' if base not in ('R', ',') else base)
    fill_rect(g, 20, 2, 23, H3-3, ':')          # 中轴登阶道
    fill_rect(g, 2, 15, W3-3, 18, ':')          # 环山道
    fill_rect(g, 18, 20, 25, H3-3, ':')
    if key == 'jianhe':
        for y in (6, 12, 18, 24):
            fill_rect(g, y//2, y, 43-y//2, y+1, 's')
            g[y][y//2] = 'R'; g[y][43-y//2] = 'R'
        fill_rect(g, 8, 6, 12, 10, '#'); fill_rect(g, 8, 6, 12, 6, 'o')
        fill_rect(g, 32, 6, 36, 10, '#'); fill_rect(g, 32, 6, 36, 6, 'o')
        fill_rect(g, 10, 22, 14, 26, 'W'); fill_rect(g, 30, 22, 34, 26, 'W')
    elif key == 'tiangong':
        for x in (6, 12, 18, 24, 30, 36):
            fill_rect(g, x, 5, x+2, 8, 'O'); fill_rect(g, x, 10, x+2, 11, 'x')
        fill_rect(g, 8, 22, 12, 26, 'O'); fill_rect(g, 30, 22, 34, 26, 'O')
        fill_rect(g, 20, 22, 24, 23, 'b')
    elif key == 'bailu':
        for x in (6, 12, 18, 24, 30, 36):
            fill_rect(g, x, 5, x+2, 10, 'h' if x % 4 else 'f')
        for x in (8, 30):
            fill_rect(g, x, 20, x+2, 28, '~'); fill_rect(g, x, 22, x+2, 23, '='); fill_rect(g, x, 26, x+2, 27, '=')
        fill_rect(g, 20, 22, 24, 23, 'S')
    else:
        for x in (6, 12, 18, 24, 30, 36):
            fill_rect(g, x, 5, x+2, 9, 'n'); fill_rect(g, x, 10, x+2, 11, 'f')
        fill_rect(g, 20, 20, 24, 21, 'R')
        for x,y in [(8,24),(36,24),(14,28),(30,28)]:
            g[y][x] = 'T'
    valley_x = next(v for k2, v, _t in SECT_PORTALS if k2 == key)
    sites = [
        dict(id='return.'+key,kind='portal',label='下山 · 雾汀谷',pos=(22,29),target_map='map.wuting',target_pos=(valley_x,8)),
        dict(id='hall.'+key,kind='sign',label='藏经阁 · 门务',pos=(22,6),text='门中弟子可交药、换卷或辞别。'),
        dict(id='gather.'+key,kind='gather',label=gather_label,pos=(6,15),harvest=harvest),
        dict(id='record.'+key,kind='sign',label='宗门风云榜',pos=(38,15),text='灵脉易主，弟子往来，四宗分治。')]
    check(g,W3,H3,(22,28),[(it['id'],it['pos']) for it in sites],key)
    emit_map('map.'+key,title,desc,[''.join(r) for r in g],(22,28),[],sites)

with open('data/maps.toml', 'w', encoding='utf-8', newline='\n') as f:
    f.write('\n'.join(out).rstrip() + '\n')
print('maps.toml written: village %dx%d, forest %dx%d (enemies %d), 5 interiors + 雾汀谷 + 四座山门' % (
    len(rows_v[0]), len(rows_v), len(rows_f[0]), len(rows_f), len(ENEMIES_F)))

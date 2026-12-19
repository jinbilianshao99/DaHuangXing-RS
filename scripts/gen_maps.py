
import io, sys
sys.stdout = io.TextIOWrapper(sys.stdout.buffer, encoding='utf-8')
from collections import deque

legend = {
  '.': 'grass', ',': 'dark_grass', ':': 'path', '~': 'water',
  'T': 'tree', 'R': 'rock', '#': 'wall', '_': 'floor', '=': 'bridge',
}
blocked = set('~TR#')

def new_grid(w, h, fill):
    return [[fill]*w for _ in range(h)]

def fill_rect(g, x0, y0, x1, y1, ch):
    for y in range(y0, y1+1):
        for x in range(x0, x1+1):
            g[y][x] = ch

def house(g, x0, y0, x1, y1, door):
    fill_rect(g, x0, y0, x1, y1, '#')
    fill_rect(g, x0+1, y0+1, x1-1, y1-1, '_')
    g[door[1]][door[0]] = ':'
    g[door[1]-1][door[0]] = '_'

def check(g, w, h, spawn, positions, name):
    assert g[spawn[1]][spawn[0]] not in blocked, (name, 'spawn blocked')
    seen = [[False]*w for _ in range(h)]
    q = deque([spawn]); seen[spawn[1]][spawn[0]] = True
    while q:
        x, y = q.popleft()
        for dx, dy in ((1,0),(-1,0),(0,1),(0,-1)):
            nx, ny = x+dx, y+dy
            if 0 <= nx < w and 0 <= ny < h and not seen[ny][nx] and g[ny][nx] not in blocked:
                seen[ny][nx] = True; q.append((nx, ny))
    for label, (x, y) in positions:
        assert 0 <= x < w and 0 <= y < h, (name, label, 'oob')
        assert g[y][x] not in blocked, (name, label, 'blocked', g[y][x])
        assert seen[y][x], (name, label, 'unreachable')

# ---------------- map.shidengdu ----------------
W, H = 40, 30
g = new_grid(W, H, '.')
for x in range(W):
    g[0][x] = 'T'; g[H-1][x] = 'T'
for y in range(H):
    g[y][0] = 'T'; g[y][W-1] = 'T'
# river with bridge
for y in range(1, H-1):
    for x in range(33, 36):
        g[y][x] = '~'
for y in (14, 15):
    for x in range(33, 36):
        g[y][x] = '='
# houses
house(g, 6, 4, 10, 7, (8, 7))
house(g, 24, 5, 28, 8, (26, 8))
house(g, 6, 20, 10, 23, (8, 20))
house(g, 24, 20, 28, 23, (26, 20))
# plaza
fill_rect(g, 15, 11, 23, 17, ':')
# main road
for x in range(1, 33):
    g[14][x] = ':'; g[15][x] = ':'
for x in range(36, 39):
    g[14][x] = ':'; g[15][x] = ':'
# vertical paths
for y in range(8, 20):
    g[y][8] = ':'
for y in range(9, 20):
    g[y][26] = ':'
g[20][26] = ':'
g[19][26] = ':'
# scattered trees
for (x, y) in [(3,5),(4,10),(12,6),(13,22),(30,5),(31,10),(29,26),(12,26),(3,25),(36,26),(37,5),(30,28),(2,28),(37,28),(14,9),(29,9),(14,24),(30,24)]:
    g[y][x] = 'T'
# small pond
for (x, y) in [(12,11),(13,11),(12,12),(13,12)]:
    g[y][x] = '~'

spawn1 = (20, 15)
npcs1 = [
  ('npc.cen_po', '岑婆婆', (17, 13)),
  ('npc.village_head', '村长·石伯', (23, 13)),
  ('npc.blacksmith', '铁匠·老秦', (9, 19)),
  ('npc.herbalist', '药童·阿芷', (25, 19)),
  ('npc.peddler', '货郎·周', (18, 16)),
  ('npc.child', '孩童·小满', (22, 16)),
]
board1 = (21, 12)
portal1 = (37, 14)
check(g, W, H, spawn1, [('npc', p) for _,_,p in npcs1] + [('board', board1), ('portal', portal1)], 'shidengdu')
rows1 = [''.join(r) for r in g]

# ---------------- map.heifenglin ----------------
W2, H2 = 56, 44
g2 = new_grid(W2, H2, 'T')
fill_rect(g2, 1, 17, 6, 23, ',')
fill_rect(g2, 6, 19, 16, 21, ',')
fill_rect(g2, 16, 14, 25, 26, ',')
fill_rect(g2, 25, 19, 28, 21, ',')
fill_rect(g2, 28, 11, 39, 29, ',')
fill_rect(g2, 39, 13, 43, 16, ',')
fill_rect(g2, 43, 6, 54, 32, ',')
for x in range(W2):
    g2[0][x] = 'T'; g2[H2-1][x] = 'T'
for y in range(H2):
    g2[y][0] = 'T'; g2[y][W2-1] = 'T'
for (x, y) in [(46,9),(51,12),(52,26),(45,29),(49,8),(33,14),(36,25),(20,16),(23,25),(4,22),(30,12),(38,28),(47,30)]:
    g2[y][x] = 'R'
spawn2 = (3, 20)
portal2 = (2, 20)
enemies2 = [
  (1001, 'enemy.wolf', (19, 18)), (1002, 'enemy.wolf', (22, 21)), (1003, 'enemy.wolf', (20, 24)),
  (1004, 'enemy.wolf', (17, 16)), (1005, 'enemy.wolf', (24, 16)), (1006, 'enemy.wolf', (23, 24)),
  (1007, 'enemy.wolf', (46, 14)), (1008, 'enemy.wolf', (45, 22)),
  (1101, 'enemy.vine', (31, 14)), (1102, 'enemy.vine', (34, 23)), (1103, 'enemy.vine', (37, 17)),
  (1201, 'enemy.shade', (16, 25)), (1202, 'enemy.shade', (29, 27)), (1203, 'enemy.shade', (41, 14)),
  (2001, 'enemy.boss.wolf_king', (48, 18)),
]
check(g2, W2, H2, spawn2, [('portal', portal2)] + [(str(i), p) for i, _, p in enemies2], 'heifenglin')
rows2 = [''.join(r) for r in g2]

def toml_str(s):
    return '"' + s.replace('\\', '\\\\').replace('"', '\\"') + '"'

out = []
out.append('schema_version = 1')
out.append('')
out.append('[[maps]]')
out.append('id = "map.shidengdu"')
out.append('name = "石灯渡"')
out.append('desc = "凡间村落，灵脉衰微却民风淳朴。村口悬赏板常贴有除妖榜文。"')
out.append('width = %d' % W)
out.append('height = %d' % H)
out.append('tile_size_px = 32')
out.append('tiles = [')
for r in rows1:
    out.append('  %s,' % toml_str(r))
out.append(']')
out.append('spawn = [%d, %d]' % spawn1)
out.append('[maps.legend]')
for k, v in legend.items():
    out.append('%s = %s' % (toml_str(k), toml_str(v)))
for nid, name, (x, y) in npcs1:
    out.append('[[maps.npcs]]')
    out.append('id = %s' % toml_str(nid))
    out.append('name = %s' % toml_str(name))
    out.append('pos = [%d, %d]' % (x, y))
out.append('[[maps.interactables]]')
out.append('id = "board.shidengdu.bounty"')
out.append('kind = "bounty_board"')
out.append('label = "悬赏板"')
out.append('pos = [%d, %d]' % board1)
out.append('text = "石灯渡悬赏板，墨迹未干的榜文在风里轻响。"')
out.append('[[maps.interactables]]')
out.append('id = "portal.shidengdu.heifenglin"')
out.append('kind = "portal"')
out.append('label = "通往黑风林"')
out.append('pos = [%d, %d]' % portal1)
out.append('target_map = "map.heifenglin"')
out.append('target_pos = [3, 20]')
out.append('text = "渡过石桥，便是黑风林。"')
out.append('')
out.append('[[maps]]')
out.append('id = "map.heifenglin"')
out.append('name = "黑风林"')
out.append('desc = "妖兽盘踞的密林，越往深处妖气越重。黑风狼王盘踞在林东空地。"')
out.append('width = %d' % W2)
out.append('height = %d' % H2)
out.append('tile_size_px = 32')
out.append('tiles = [')
for r in rows2:
    out.append('  %s,' % toml_str(r))
out.append(']')
out.append('spawn = [%d, %d]' % spawn2)
out.append('[maps.legend]')
for k, v in legend.items():
    out.append('%s = %s' % (toml_str(k), toml_str(v)))
out.append('[[maps.interactables]]')
out.append('id = "portal.heifenglin.shidengdu"')
out.append('kind = "portal"')
out.append('label = "返回石灯渡"')
out.append('pos = [%d, %d]' % portal2)
out.append('target_map = "map.shidengdu"')
out.append('target_pos = [36, 14]')
out.append('text = "沿来路返回石灯渡。"')
for eid, enemy, (x, y) in enemies2:
    out.append('[[maps.enemies]]')
    out.append('id = %d' % eid)
    out.append('enemy = %s' % toml_str(enemy))
    out.append('pos = [%d, %d]' % (x, y))
out.append('')

open('data/maps.toml', 'w', encoding='utf-8', newline='\n').write('\n'.join(out))
print('maps.toml written', len(rows1), len(rows2), 'rows')
print('shidengdu row width', set(len(r) for r in rows1), 'heifenglin row width', set(len(r) for r in rows2))
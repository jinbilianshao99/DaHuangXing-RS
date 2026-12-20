//! Shared helpers for collision, movement, events and time.

use bevy_ecs::prelude::*;
use dhx_content::types::TileKind;
use dhx_model::event::{DomainEvent, EventKind};
use dhx_model::geometry::{Pos, TILE_UNITS, Vec2};

use crate::components::{CurrentMap, EVENT_BUFFER_LIMIT, EventBus, IdAlloc};

/// Allocate the next stable domain entity id (drops, projectiles, summons).
pub fn alloc_entity(world: &mut World) -> u64 {
    let mut a = world.resource_mut::<IdAlloc>();
    let id = a.next_entity;
    a.next_entity += 1;
    id
}

/// Push a domain event into the bounded event bus.
pub fn emit(world: &mut World, kind: EventKind) {
    let (tick, world_minute) = {
        let c = world.resource::<crate::components::ClockRes>();
        (c.tick, c.world_minute)
    };
    let mut bus = world.resource_mut::<EventBus>();
    let event_id = bus.next_id;
    bus.next_id += 1;
    if bus.events.len() >= EVENT_BUFFER_LIMIT {
        bus.events.pop_front();
        bus.overflow_dropped += 1;
    }
    bus.events.push_back(DomainEvent {
        event_id,
        tick,
        world_minute,
        kind,
    });
}

pub fn toast(world: &mut World, text: impl Into<String>, level: &str) {
    emit(
        world,
        EventKind::Toast {
            text: text.into(),
            level: level.to_string(),
        },
    );
}

pub fn error_event(world: &mut World, code: &str, message: impl Into<String>) {
    emit(
        world,
        EventKind::Error {
            code: code.to_string(),
            message: message.into(),
        },
    );
}

/// True when the circle at `pos` with `radius` overlaps a blocked tile or leaves the map.
pub fn circle_collides(
    grid: &[Vec<TileKind>],
    width: i32,
    height: i32,
    pos: Pos,
    radius: i32,
) -> bool {
    let tx0 = (pos.x - radius).div_euclid(TILE_UNITS);
    let tx1 = (pos.x + radius).div_euclid(TILE_UNITS);
    let ty0 = (pos.y - radius).div_euclid(TILE_UNITS);
    let ty1 = (pos.y + radius).div_euclid(TILE_UNITS);
    for ty in ty0..=ty1 {
        for tx in tx0..=tx1 {
            if tx < 0 || ty < 0 || tx >= width || ty >= height {
                return true;
            }
            if !grid[ty as usize][tx as usize].is_blocked() {
                continue;
            }
            let min_x = tx * TILE_UNITS;
            let max_x = min_x + TILE_UNITS;
            let min_y = ty * TILE_UNITS;
            let max_y = min_y + TILE_UNITS;
            let cx = pos.x.clamp(min_x, max_x);
            let cy = pos.y.clamp(min_y, max_y);
            let dx = i64::from(pos.x - cx);
            let dy = i64::from(pos.y - cy);
            let r = i64::from(radius);
            if dx * dx + dy * dy < r * r {
                return true;
            }
        }
    }
    false
}

/// Move a circle by `delta`, sliding along walls; large deltas are sub-stepped so
/// fast projectiles/dashes cannot tunnel through blocked tiles.
pub fn move_circle(
    grid: &[Vec<TileKind>],
    width: i32,
    height: i32,
    pos: Pos,
    delta: Vec2,
    radius: i32,
) -> Pos {
    let len = delta.length();
    if len == 0 {
        return pos;
    }
    let steps = ((len + 99) / 100).max(1) as i32;
    let step = Vec2::new(delta.x / steps, delta.y / steps);
    let mut cur = pos;
    for _ in 0..steps {
        let cand = Pos::new(cur.x + step.x, cur.y + step.y);
        if !circle_collides(grid, width, height, cand, radius) {
            cur = cand;
            continue;
        }
        if step.x != 0 {
            let cx = Pos::new(cur.x + step.x, cur.y);
            if !circle_collides(grid, width, height, cx, radius) {
                cur = cx;
            }
        }
        if step.y != 0 {
            let cy = Pos::new(cur.x, cur.y + step.y);
            if !circle_collides(grid, width, height, cy, radius) {
                cur = cy;
            }
        }
    }
    cur
}

/// World position of a tile's centre in sub-units.
pub fn tile_center(tile: [i32; 2]) -> Pos {
    Pos::new(
        tile[0] * TILE_UNITS + TILE_UNITS / 2,
        tile[1] * TILE_UNITS + TILE_UNITS / 2,
    )
}

/// Normalized direction (length 1000) from `from` to `to`; zero if identical.
pub fn dir_towards(from: Pos, to: Pos) -> Vec2 {
    let d = from.delta(to);
    d.normalized_to(1000)
}

/// Integer cosine in basis points for an angle in degrees (rounded to 1e-4, so
/// platform libm ulp differences cannot change the rounded result).
pub fn cos_deg_bp(deg: i32) -> i32 {
    ((f64::from(deg)).to_radians().cos() * 10_000.0).round() as i32
}

/// Directional cone test: returns true when `target - origin` lies within ±arc/2 of `aim`.
pub fn in_arc(origin: Pos, aim: Vec2, target: Pos, arc_deg: i32) -> bool {
    let d = origin.delta(target);
    let dl = d.length();
    let al = aim.length();
    if dl == 0 || al == 0 {
        return false;
    }
    let dot = d.dot(aim);
    let threshold = i64::from(cos_deg_bp(arc_deg / 2));
    // dot / (|d| * |aim|) >= cos(arc/2)  <=>  dot * 10000 >= threshold_bp * |d| * |aim|
    dot * 10_000 >= threshold * dl * al
}

/// 瞬发直线（剑气）的终点：沿 `aim`（长度约 1000）前进，遇阻挡格或地图边界即止。
/// 以 100 子单位（0.1 格）为步长采样，避免高速直线穿墙。
pub fn beam_endpoint(
    grid: &[Vec<TileKind>],
    width: i32,
    height: i32,
    origin: Pos,
    aim: Vec2,
    range: i32,
) -> Pos {
    if aim.length() == 0 || range <= 0 {
        return origin;
    }
    let steps = (range / 100).max(1);
    let mut last = origin;
    for k in 1..=steps {
        let dist = i64::from(range) * i64::from(k) / i64::from(steps);
        let cand = Pos::new(
            origin.x + (i64::from(aim.x) * dist / 1000) as i32,
            origin.y + (i64::from(aim.y) * dist / 1000) as i32,
        );
        let (tx, ty) = cand.tile();
        if tx < 0 || ty < 0 || tx >= width || ty >= height {
            break;
        }
        if grid[ty as usize][tx as usize].is_blocked() {
            break;
        }
        last = cand;
    }
    last
}

/// 判断半径 `target_radius` 的圆形目标是否被从 `origin` 出发、长度 `end_dist`、
/// 半宽 `half_width` 的直线剑气覆盖（`aim` 长度约 1000）。
pub fn in_beam(
    origin: Pos,
    aim: Vec2,
    end_dist: i64,
    half_width: i32,
    target: Pos,
    target_radius: i32,
) -> bool {
    let al = aim.length();
    if al == 0 {
        return false;
    }
    let rel = origin.delta(target);
    let along = rel.dot(aim) / al;
    let r = i64::from(target_radius.max(0));
    if along + r < 0 || along - r > end_dist {
        return false;
    }
    let cross = (i64::from(rel.x) * i64::from(aim.y) - i64::from(rel.y) * i64::from(aim.x)).abs();
    let perp = cross / al;
    perp <= i64::from(half_width.max(0)) + r
}

pub fn map_grid(world: &World) -> (Vec<Vec<TileKind>>, i32, i32) {
    let m = world.resource::<CurrentMap>();
    (m.grid.clone(), m.width, m.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Vec<Vec<TileKind>> {
        vec![
            vec![TileKind::Grass, TileKind::Grass, TileKind::Grass],
            vec![TileKind::Grass, TileKind::Wall, TileKind::Grass],
            vec![TileKind::Grass, TileKind::Grass, TileKind::Grass],
        ]
    }

    #[test]
    fn circle_collision_detects_wall_and_bounds() {
        let g = grid();
        assert!(!circle_collides(&g, 3, 3, Pos::new(500, 500), 300));
        assert!(circle_collides(&g, 3, 3, Pos::new(1400, 1400), 300));
        assert!(circle_collides(&g, 3, 3, Pos::new(-500, 500), 300));
    }

    #[test]
    fn move_circle_slides_along_wall() {
        let g = grid();
        let start = Pos::new(600, 1400);
        let end = move_circle(&g, 3, 3, start, Vec2::new(900, 0), 300);
        // blocked to the right by the wall tile, but may slide vertically only if y delta != 0
        assert!(end.x <= 1100);
        let end2 = move_circle(&g, 3, 3, start, Vec2::new(900, 400), 300);
        assert!(end2.x <= 1100);
        assert!(end2.y > start.y);
    }

    #[test]
    fn beam_stops_at_wall_and_covers_circles_in_lane() {
        let g = grid();
        let aim = Vec2::new(1000, 0);
        // Row y=500 is open; wall at (1,1) is y in [1000,2000), so row y=500 passes under it.
        assert_eq!(
            beam_endpoint(&g, 3, 3, Pos::new(500, 500), aim, 2400),
            Pos::new(2900, 500)
        );
        // Row y=1500 hits the wall at x=1000 and stops at the last open sample.
        let blocked = beam_endpoint(&g, 3, 3, Pos::new(500, 1500), aim, 2500);
        assert_eq!(blocked, Pos::new(900, 1500));
        // Target directly ahead within range and lane is hit; behind and off-lane are not.
        assert!(in_beam(
            Pos::new(500, 500),
            aim,
            2500,
            300,
            Pos::new(2000, 700),
            250
        ));
        assert!(!in_beam(
            Pos::new(500, 500),
            aim,
            2500,
            300,
            Pos::new(2000, 1500),
            250
        ));
        assert!(!in_beam(
            Pos::new(500, 500),
            aim,
            2500,
            300,
            Pos::new(-500, 500),
            250
        ));
    }

    #[test]
    fn arc_test_accepts_front_and_rejects_behind() {
        let origin = Pos::new(0, 0);
        let aim = Vec2::new(1000, 0);
        assert!(in_arc(origin, aim, Pos::new(1000, 0), 110));
        assert!(in_arc(origin, aim, Pos::new(1000, 500), 110));
        assert!(!in_arc(origin, aim, Pos::new(-1000, 0), 110));
        assert!(in_arc(origin, aim, Pos::new(1000, 900), 110));
        assert!(!in_arc(origin, aim, Pos::new(1000, 1500), 110));
    }
}

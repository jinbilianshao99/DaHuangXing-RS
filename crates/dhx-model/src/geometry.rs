//! Integer/fixed-point geometry. Logical coordinates are sub-units of a tile:
//! one tile is `TILE_UNITS` sub-units (no floating point enters the simulation).

use serde::{Deserialize, Serialize};

/// Fixed-point sub-units per tile (one tile renders as 32 px at 32 px/tile).
pub const TILE_UNITS: i32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct Vec2 {
    pub x: i32,
    pub y: i32,
}

impl Pos {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Tile coordinate using Euclidean division so negative coordinates map consistently.
    pub const fn tile(self) -> (i32, i32) {
        (self.x.div_euclid(TILE_UNITS), self.y.div_euclid(TILE_UNITS))
    }

    pub fn offset(self, v: Vec2) -> Pos {
        Pos::new(self.x.saturating_add(v.x), self.y.saturating_add(v.y))
    }

    pub fn dist_sq(self, other: Pos) -> i64 {
        let dx = i64::from(self.x) - i64::from(other.x);
        let dy = i64::from(self.y) - i64::from(other.y);
        dx * dx + dy * dy
    }

    pub fn dist(self, other: Pos) -> i64 {
        isqrt(self.dist_sq(other) as u64) as i64
    }

    pub fn delta(self, other: Pos) -> Vec2 {
        Vec2::new(other.x - self.x, other.y - self.y)
    }
}

impl Vec2 {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub const fn zero() -> Self {
        Self { x: 0, y: 0 }
    }

    pub fn length_sq(self) -> i64 {
        i64::from(self.x) * i64::from(self.x) + i64::from(self.y) * i64::from(self.y)
    }

    pub fn length(self) -> i64 {
        isqrt(self.length_sq() as u64) as i64
    }

    /// Scale this vector to an exact length (integer, rounded to nearest).
    pub fn normalized_to(self, len: i32) -> Vec2 {
        let l = self.length();
        if l == 0 {
            return Vec2::zero();
        }
        Vec2::new(
            (i64::from(self.x) * i64::from(len) / l) as i32,
            (i64::from(self.y) * i64::from(len) / l) as i32,
        )
    }

    /// Dot product of two vectors (used for melee arcs).
    pub fn dot(self, other: Vec2) -> i64 {
        i64::from(self.x) * i64::from(other.x) + i64::from(self.y) * i64::from(other.y)
    }

    /// Normalize a raw input direction to a unit-ish vector; diagonals are scaled by 0.7071.
    pub fn from_input(dx: i32, dy: i32) -> Vec2 {
        let dx = dx.clamp(-1, 1);
        let dy = dy.clamp(-1, 1);
        if dx == 0 && dy == 0 {
            return Vec2::zero();
        }
        if dx != 0 && dy != 0 {
            Vec2::new(dx * 707, dy * 707)
        } else {
            Vec2::new(dx * 1000, dy * 1000)
        }
    }
}

/// Integer square root (floor). Deterministic and overflow-free for u64 inputs.
pub fn isqrt(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let mut x = 1u64 << (64 - n.leading_zeros()).div_ceil(2);
    loop {
        let y = (x + n / x) / 2;
        if y >= x {
            return x;
        }
        x = y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isqrt_works() {
        assert_eq!(isqrt(0), 0);
        assert_eq!(isqrt(1), 1);
        assert_eq!(isqrt(3), 1);
        assert_eq!(isqrt(4), 2);
        assert_eq!(isqrt(1_000_000), 1000);
        assert_eq!(isqrt(u64::MAX - 1), 4294967295);
    }

    #[test]
    fn euclidean_tile_mapping_handles_negative_coords() {
        let p = Pos::new(-1, -1000);
        assert_eq!(p.tile(), (-1, -1));
        assert_eq!(Pos::new(0, 999).tile(), (0, 0));
    }

    #[test]
    fn diagonal_input_is_scaled() {
        let v = Vec2::from_input(1, 1);
        assert_eq!((v.x, v.y), (707, 707));
        assert_eq!(Vec2::from_input(0, 0), Vec2::zero());
        assert_eq!(Vec2::from_input(5, -1), Vec2::new(707, -707));
    }
}

//! Map spawning and map travel. Non-player entities are rebuilt from the registry
//! and persistent state (dead enemies, ground drops) on every map change.

use std::collections::HashSet;

use bevy_ecs::prelude::*;
use dhx_content::ContentRegistry;
use dhx_content::types::EnemyKind;
use dhx_model::event::EventKind;
use dhx_model::geometry::{Pos, Vec2};
use dhx_model::save::DropSave;

use crate::components::*;
use crate::error::SimError;
use crate::util::{emit, tile_center};

pub fn spawn_enemy(
    world: &mut World,
    registry: &ContentRegistry,
    id: u64,
    def_id: &str,
    pos: Pos,
    summoned: bool,
) -> Option<Entity> {
    let def = registry.enemy(def_id)?;
    let entity = world
        .spawn((
            DomainEntity(id),
            Position(pos),
            Facing(Vec2::new(0, 1000)),
            Vitals {
                hp: def.max_hp,
                max_hp: def.max_hp,
                mp: 0,
                max_mp: 0,
                shield: 0,
                shield_expires_tick: 0,
            },
            CombatStats {
                attack: def.attack,
                defense: def.defense,
                crit_bp: 0,
                move_speed: def.move_speed,
            },
            Enemy {
                def_id: def_id.to_string(),
                kind: def.kind,
                state: AiState::Idle,
                aggro: false,
                hidden: def.kind == EnemyKind::Ambusher && !summoned,
                next_attack_tick: 0,
                recovery_end_tick: 0,
                pending: None,
                charge_dir: Vec2::zero(),
                charge_until_tick: 0,
                charge_hit: false,
                charge_mult_bp: 10_000,
                next_slam_tick: 0,
                next_charge_tick: 0,
                phase: 1,
                summoned,
                statuses: Vec::new(),
            },
        ))
        .id();
    Some(entity)
}

/// Spawn NPCs, interactables, living enemies and ground drops of the current map.
pub fn spawn_map_entities(world: &mut World, map_id: &str) {
    let registry = world.resource::<RegistryRes>().0.clone();
    let Some(map) = registry.map(map_id) else {
        return;
    };
    // Static map objects use a reserved id range so they never consume the
    // persistent entity allocator (which would make save/load hashes drift).
    for (index, n) in map.npcs.iter().enumerate() {
        let id = 1_000_000_000 + index as u64;
        world.spawn((
            DomainEntity(id),
            Position(tile_center(n.pos)),
            Npc {
                def_id: n.id.clone(),
                name: n.name.clone(),
                dialogue: n.dialogue.clone(),
                sprite: n.sprite.clone(),
            },
        ));
    }
    for (index, it) in map.interactables.iter().enumerate() {
        let id = 1_100_000_000 + index as u64;
        world.spawn((
            DomainEntity(id),
            Position(tile_center(it.pos)),
            Interactable {
                id: it.id.clone(),
                kind: it.kind.clone(),
                label: it.label.clone(),
                text: it.text.clone(),
                target_map: it.target_map.clone(),
                target_pos: it.target_pos,
            },
        ));
    }
    let dead: HashSet<u64> = world.resource::<DeadEnemies>().ids.clone();
    for e in &map.enemies {
        if dead.contains(&e.id) {
            continue;
        }
        spawn_enemy(world, &registry, e.id, &e.enemy, tile_center(e.pos), false);
    }
    let drops: Vec<DropSave> = world
        .resource::<DropRegistry>()
        .drops
        .values()
        .filter(|d| d.map == map_id)
        .cloned()
        .collect();
    for d in drops {
        world.spawn((DomainEntity(d.id), Position(d.pos), DropTag));
    }
}

/// Remove every non-player entity from the ECS world (persistent records stay in resources).
pub fn despawn_non_player(world: &mut World) {
    let mut q = world.query_filtered::<Entity, (With<DomainEntity>, Without<PlayerTag>)>();
    let list: Vec<Entity> = q.iter(world).collect();
    for e in list {
        world.despawn(e);
    }
}

/// Teleport the player to `tile` on `map_id`, rebuilding the map entities.
pub fn travel_to(world: &mut World, map_id: &str, tile: [i32; 2]) -> Result<(), SimError> {
    let registry = world.resource::<RegistryRes>().0.clone();
    let Some(map) = registry.map(map_id) else {
        return Err(SimError::UnknownMap(map_id.to_string()));
    };
    despawn_non_player(world);
    {
        let grid = ContentRegistry::map_grid(map);
        let mut cm = world.resource_mut::<CurrentMap>();
        cm.id = map_id.to_string();
        cm.width = map.width as i32;
        cm.height = map.height as i32;
        cm.grid = grid;
    }
    let pe = world.resource::<PlayerEntity>().0;
    let in_bounds =
        tile[0] >= 0 && tile[1] >= 0 && tile[0] < map.width as i32 && tile[1] < map.height as i32;
    let target_tile = if in_bounds { tile } else { map.spawn };
    let pos = tile_center(target_tile);
    if let Some(mut p) = world.get_mut::<Position>(pe) {
        p.0 = pos;
    }
    if let Some(mut f) = world.get_mut::<Facing>(pe) {
        f.0 = Vec2::new(0, 1000);
    }
    {
        let mut pd = world.resource_mut::<PlayerData>();
        pd.cast = None;
        pd.dash = None;
        pd.statuses.clear();
        pd.meditating = false;
    }
    spawn_map_entities(world, map_id);
    emit(
        world,
        EventKind::MapChanged {
            map: map.id.clone(),
            name: map.name.clone(),
        },
    );
    Ok(())
}

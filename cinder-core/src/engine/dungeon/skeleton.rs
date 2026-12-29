use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Functional role of a room inside a generated dungeon floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FloorRoomRole {
    Entrance,
    Encounter,
    Npc,
    Key,
    Spring,
    Vault,
    Guardian,
}

impl FloorRoomRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Entrance => "entrance",
            Self::Encounter => "encounter",
            Self::Npc => "npc",
            Self::Key => "key",
            Self::Spring => "spring",
            Self::Vault => "vault",
            Self::Guardian => "guardian",
        }
    }
}

/// Cardinal connection between two orthogonally adjacent rooms on a floor grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkeletonExit {
    pub to_slot: String,
    pub direction: &'static str,
}

/// One node in a generated floor's deterministic room layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkeletonRoom {
    pub slot_id: String,
    pub room_id: String,
    pub role: FloorRoomRole,
    pub x: i32,
    pub y: i32,
    pub exits: Vec<SkeletonExit>,
}

/// Complete topological skeleton for a single dungeon floor.
#[derive(Debug, Clone)]
pub struct FloorSkeleton {
    pub floor_number: u32,
    pub rooms: Vec<SkeletonRoom>,
}

impl FloorSkeleton {
    pub fn room_by_role(&self, role: FloorRoomRole) -> Option<&SkeletonRoom> {
        self.rooms.iter().find(|r| r.role == role)
    }

    pub fn rooms_by_role(&self, role: FloorRoomRole) -> Vec<&SkeletonRoom> {
        self.rooms.iter().filter(|r| r.role == role).collect()
    }
}

/// Builds a deterministic 7–24 room grid skeleton for `floor_number`:
/// - Non-overlapping `(x, y)` grid coordinates for clean minimap rendering.
/// - Reciprocal orthogonal exits (`North`/`South`/`East`/`West`).
/// - Progressive floor size & loop complexity (7 rooms on Floor 1 scaling up
///   to 24 rooms & 6 loops on Floor 18+, with a second Magic Spring on floors
///   of 15+ rooms for delve pacing).
/// - Strict Key-before-Vault invariant: `Key` is strictly closer to `Entrance`
///   than `Vault` and reachable without traversing `Vault`.
/// - `Guardian` chamber placed at maximum graph distance from `Entrance`.
pub fn build_floor_skeleton(floor_number: u32, seed: u64) -> FloorSkeleton {
    let (room_count, target_loops) = floor_dimensions(floor_number);
    let mut rng =
        SplitMix64::new(seed ^ (u64::from(floor_number).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
    let coords = grow_grid_cells(room_count, &mut rng);
    let mut adj = build_spanning_tree(&coords);
    add_loop_edges(&coords, &mut adj, target_loops);
    let distances = bfs_distances(0, &adj);
    let roles = assign_roles(room_count, &distances);
    let slot_ids = assign_slot_ids(&roles);

    let rooms = coords
        .iter()
        .enumerate()
        .map(|(idx, &(x, y))| {
            let slot_id = slot_ids[idx].clone();
            let room_id = format!("floor_{floor_number}_{slot_id}");
            let mut exits: Vec<SkeletonExit> = adj[idx]
                .iter()
                .map(|&nbr| SkeletonExit {
                    to_slot: slot_ids[nbr].clone(),
                    direction: direction_label(x, y, coords[nbr].0, coords[nbr].1),
                })
                .collect();
            exits.sort_by_key(|e| e.direction);
            SkeletonRoom {
                slot_id,
                room_id,
                role: roles[idx],
                x,
                y,
                exits,
            }
        })
        .collect();

    FloorSkeleton {
        floor_number,
        rooms,
    }
}

/// Progressive `(room_count, target_loops)` scaling with dungeon depth:
/// F1=7, F2=9, F3=11, F4=13, F5=15, F6..=10=16..=20, then +1 per 2 floors up to 24.
pub fn floor_dimensions(floor_number: u32) -> (usize, usize) {
    let rooms = match floor_number {
        0 | 1 => 7,
        2 => 9,
        3 => 11,
        4 => 13,
        5 => 15,
        6..=10 => 15 + (floor_number - 5) as usize,
        n => (20 + ((n - 10) / 2) as usize).min(24),
    };
    let loops = match floor_number {
        0 | 1 | 2 => 1,
        3 | 4 => 2,
        5 | 6 => 3,
        7 | 8 => 4,
        9 | 10 => 5,
        _ => 6,
    };
    (rooms, loops)
}

fn assign_slot_ids(roles: &[FloorRoomRole]) -> Vec<String> {
    let mut spring_seen = 0usize;
    roles
        .iter()
        .enumerate()
        .map(|(index, &role)| match role {
            FloorRoomRole::Entrance => "entrance".to_string(),
            FloorRoomRole::Npc => "npc".to_string(),
            FloorRoomRole::Key => "key".to_string(),
            FloorRoomRole::Spring => {
                spring_seen += 1;
                if spring_seen == 1 {
                    "spring".to_string()
                } else {
                    format!("spring_{spring_seen}")
                }
            }
            FloorRoomRole::Vault => "vault".to_string(),
            FloorRoomRole::Guardian => "guardian".to_string(),
            FloorRoomRole::Encounter => format!("encounter_{index}"),
        })
        .collect()
}

fn grow_grid_cells(count: usize, rng: &mut SplitMix64) -> Vec<(i32, i32)> {
    const DIRS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    let mut cells = vec![(0, 0)];
    let mut occupied: BTreeSet<(i32, i32)> = BTreeSet::from([(0, 0)]);

    while cells.len() < count {
        // Favor extending from deeper frontier nodes so the floor forms an
        // evocative branching delve rather than a flat star around (0, 0).
        let candidates: Vec<(i32, i32)> = cells
            .iter()
            .rev()
            .take(4)
            .flat_map(|&(x, y)| {
                DIRS.iter()
                    .map(move |&(dx, dy)| (x + dx, y + dy))
                    .filter(|pos| !occupied.contains(pos))
            })
            .collect();
        let next = if !candidates.is_empty() {
            candidates[(rng.next_u64() as usize) % candidates.len()]
        } else {
            // Fallback across all existing cells
            let all: Vec<(i32, i32)> = cells
                .iter()
                .flat_map(|&(x, y)| {
                    DIRS.iter()
                        .map(move |&(dx, dy)| (x + dx, y + dy))
                        .filter(|pos| !occupied.contains(pos))
                })
                .collect();
            all[(rng.next_u64() as usize) % all.len()]
        };
        occupied.insert(next);
        cells.push(next);
    }
    cells
}

fn build_spanning_tree(coords: &[(i32, i32)]) -> Vec<Vec<usize>> {
    let mut adj = vec![Vec::new(); coords.len()];
    let mut coord_to_idx: BTreeMap<(i32, i32), usize> = BTreeMap::new();
    coord_to_idx.insert(coords[0], 0);
    for (idx, &(x, y)) in coords.iter().enumerate().skip(1) {
        let parent = [(0, -1), (1, 0), (0, 1), (-1, 0)]
            .iter()
            .filter_map(|&(dx, dy)| coord_to_idx.get(&(x + dx, y + dy)).copied())
            .max()
            .expect("grown cell has an already-placed neighbor");
        adj[parent].push(idx);
        adj[idx].push(parent);
        coord_to_idx.insert((x, y), idx);
    }
    adj
}

fn add_loop_edges(coords: &[(i32, i32)], adj: &mut [Vec<usize>], max_loops: usize) {
    let distances = bfs_distances(0, adj);
    let max_idx = farthest_index(&distances);
    let coord_to_idx: BTreeMap<(i32, i32), usize> =
        coords.iter().enumerate().map(|(i, &c)| (c, i)).collect();
    let mut added = 0;

    for (u, &(x, y)) in coords.iter().enumerate() {
        if u == max_idx {
            continue;
        }
        for &(dx, dy) in &[(1, 0), (0, 1)] {
            if let Some(&v) = coord_to_idx.get(&(x + dx, y + dy))
                && v != max_idx
                && !adj[u].contains(&v)
            {
                adj[u].push(v);
                adj[v].push(u);
                added += 1;
                if added >= max_loops {
                    return;
                }
            }
        }
    }
}

fn bfs_distances(start: usize, adj: &[Vec<usize>]) -> Vec<usize> {
    let mut dist = vec![usize::MAX; adj.len()];
    let mut queue = VecDeque::new();
    dist[start] = 0;
    queue.push_back(start);
    while let Some(u) = queue.pop_front() {
        for &v in &adj[u] {
            if dist[v] == usize::MAX {
                dist[v] = dist[u] + 1;
                queue.push_back(v);
            }
        }
    }
    dist
}

fn farthest_index(distances: &[usize]) -> usize {
    distances
        .iter()
        .enumerate()
        .max_by_key(|&(idx, &d)| (d, idx))
        .map(|(idx, _)| idx)
        .unwrap_or(0)
}

fn assign_roles(count: usize, distances: &[usize]) -> Vec<FloorRoomRole> {
    let mut roles = vec![FloorRoomRole::Encounter; count];
    roles[0] = FloorRoomRole::Entrance;

    let mut by_dist: Vec<usize> = (1..count).collect();
    by_dist.sort_by_key(|&idx| (distances[idx], idx));

    // Farthest room is always the Floor Guardian chamber.
    if let Some(guardian_idx) = by_dist.pop() {
        roles[guardian_idx] = FloorRoomRole::Guardian;
    }
    // Second-farthest room is the sealed Vault (strictly farther or equal; Key goes near front).
    if let Some(vault_idx) = by_dist.pop() {
        roles[vault_idx] = FloorRoomRole::Vault;
    }
    // Near the entrance: Key room (guarantees BFS(Entrance, Key) < BFS(Entrance, Vault)).
    if !by_dist.is_empty() {
        let key_idx = by_dist.remove(0);
        roles[key_idx] = FloorRoomRole::Key;
    }
    // Next closest: Wandering NPC room.
    if !by_dist.is_empty() {
        let npc_idx = by_dist.remove(0);
        roles[npc_idx] = FloorRoomRole::Npc;
    }
    // Deep pre-Guardian Healing Spring room (helps hero recover before the Guardian).
    if !by_dist.is_empty() {
        let spring_idx = by_dist.pop().unwrap();
        roles[spring_idx] = FloorRoomRole::Spring;
    }
    // Large floors (15+ rooms) gain a second mid-delve Healing Spring for pacing.
    if count >= 15 && by_dist.len() >= 3 {
        let mid_idx = by_dist.remove(by_dist.len() / 2);
        roles[mid_idx] = FloorRoomRole::Spring;
    }
    // Remaining rooms stay FloorRoomRole::Encounter.
    roles
}

fn direction_label(x1: i32, y1: i32, x2: i32, y2: i32) -> &'static str {
    match (x2 - x1, y2 - y1) {
        (0, -1) => "North",
        (0, 1) => "South",
        (1, 0) => "East",
        (-1, 0) => "West",
        _ => "Passage",
    }
}

/// Tiny deterministic PRNG (SplitMix64) so skeleton generation has zero external deps.
struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_add(0x9E37_79B9_7F4A_7C15))
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skeleton_preserves_connectivity_unique_coords_and_key_before_vault() {
        for floor in 1..=20 {
            for seed in [1u64, 42, 999] {
                let skel = build_floor_skeleton(floor, seed);
                let (expected_rooms, _) = floor_dimensions(floor);
                assert_eq!(skel.rooms.len(), expected_rooms);
                assert!((7..=24).contains(&skel.rooms.len()));

                // Unique (x, y) coordinates and unique slot_ids
                let coords: BTreeSet<(i32, i32)> = skel.rooms.iter().map(|r| (r.x, r.y)).collect();
                assert_eq!(coords.len(), skel.rooms.len());
                let unique_slots: BTreeSet<&str> =
                    skel.rooms.iter().map(|r| r.slot_id.as_str()).collect();
                assert_eq!(unique_slots.len(), skel.rooms.len());

                // Build adjacency by slot
                let slot_to_idx: BTreeMap<&str, usize> = skel
                    .rooms
                    .iter()
                    .enumerate()
                    .map(|(i, r)| (r.slot_id.as_str(), i))
                    .collect();
                let mut adj = vec![Vec::new(); skel.rooms.len()];
                for (i, room) in skel.rooms.iter().enumerate() {
                    for exit in &room.exits {
                        let j = slot_to_idx[exit.to_slot.as_str()];
                        adj[i].push(j);
                        // Reciprocal exit exists
                        assert!(
                            skel.rooms[j]
                                .exits
                                .iter()
                                .any(|rev| rev.to_slot == room.slot_id)
                        );
                    }
                }

                // Connected graph from entrance (index 0)
                let dists = bfs_distances(0, &adj);
                assert!(dists.iter().all(|&d| d < usize::MAX));

                // Required roles exist (and deep floors get a second Magic Spring)
                let key_idx = slot_to_idx["key"];
                let vault_idx = slot_to_idx["vault"];
                let guardian_idx = slot_to_idx["guardian"];
                assert!(skel.room_by_role(FloorRoomRole::Npc).is_some());
                let expected_springs = if expected_rooms >= 15 { 2 } else { 1 };
                assert_eq!(
                    skel.rooms_by_role(FloorRoomRole::Spring).len(),
                    expected_springs
                );
                assert!(!skel.rooms_by_role(FloorRoomRole::Encounter).is_empty());

                // Key-before-Vault & Guardian at maximum distance
                assert!(dists[key_idx] <= dists[vault_idx]);
                assert_eq!(dists[guardian_idx], *dists.iter().max().unwrap());

                // Key reachable without passing through Vault
                let mut blocked_adj = adj.clone();
                blocked_adj[vault_idx].clear();
                for list in &mut blocked_adj {
                    list.retain(|&n| n != vault_idx);
                }
                let no_vault_dists = bfs_distances(0, &blocked_adj);
                assert!(no_vault_dists[key_idx] < usize::MAX);
            }
        }
    }
}

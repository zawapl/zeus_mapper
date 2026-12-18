use crate::map_helper::map_accessor::MapAccessor;
use crate::map_helper::map_position::MapPosition;
use crate::prelude::MAX_MAP_SIZE;
use crate::prelude::TerrainTypeFlags;

const ROOT_OFFSET_AXIS_MASK: u8 = 0b111;
const ROOT_OFFSET_MASK: u8 = 0b111_111;
const TILE_SIZE_GROUP_MASK: u8 = 0xf;

/// A clockwise rotation of the map view in 90 degree steps.
///
/// View positions are where grid positions are shown on screen once the map is turned by the rotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MapRotation {
    R0,
    R90,
    R180,
    R270,
}

impl MapRotation {
    /// Returns the view position at which the given grid position is shown.
    pub fn view_position(&self, grid_position: &MapPosition) -> MapPosition {
        let last = MAX_MAP_SIZE as u16 - 1;
        let (x, y) = self.rotate_coordinates(grid_position.x(), grid_position.y(), last);
        return MapPosition::from_x_y(x, y);
    }

    /// Returns the grid position shown at the given view position.
    pub fn grid_position(&self, view_position: &MapPosition) -> MapPosition {
        return self.inverse().view_position(view_position);
    }

    /// Rotates a packed offset from the minimum corner of a multi-tile group and returns it packed the same way.
    ///
    /// The group size comes from the low nibble of the tile size.
    /// Bits outside the packed offset are kept, as is the offset of a single tile or of a tile outside its group.
    pub fn rotate_root_offset(self, root_offset: u8, tile_size: u8) -> u8 {
        let last = (tile_size & TILE_SIZE_GROUP_MASK) as u16;
        let dx = (root_offset & ROOT_OFFSET_AXIS_MASK) as u16;
        let dy = ((root_offset >> 3) & ROOT_OFFSET_AXIS_MASK) as u16;

        if last == 0 || dx > last || dy > last {
            return root_offset;
        }

        let (rotated_dx, rotated_dy) = self.rotate_coordinates(dx, dy, last);
        return (root_offset & !ROOT_OFFSET_MASK) | rotated_dx as u8 | ((rotated_dy as u8) << 3);
    }

    fn inverse(&self) -> MapRotation {
        return match self {
            MapRotation::R0 => MapRotation::R0,
            MapRotation::R90 => MapRotation::R270,
            MapRotation::R180 => MapRotation::R180,
            MapRotation::R270 => MapRotation::R90,
        };
    }

    fn rotate_coordinates(&self, x: u16, y: u16, last: u16) -> (u16, u16) {
        return match self {
            MapRotation::R0 => (x, y),
            MapRotation::R90 => (last - y, x),
            MapRotation::R180 => (last - x, last - y),
            MapRotation::R270 => (y, last - x),
        };
    }
}

/// A map accessor that answers for view positions of a rotated map.
///
/// Every value is the one the tile would hold if the map data itself had been rotated.
pub struct RotatedMapAccessor<'a, A: MapAccessor> {
    inner: &'a A,
    rotation: MapRotation,
}

impl<'a, A: MapAccessor> RotatedMapAccessor<'a, A> {
    pub fn new(inner: &'a A, rotation: MapRotation) -> Self {
        return RotatedMapAccessor { inner, rotation };
    }

    fn grid_position(&self, view_position: &MapPosition) -> MapPosition {
        return self.rotation.grid_position(view_position);
    }
}

impl<A: MapAccessor> MapAccessor for RotatedMapAccessor<'_, A> {
    fn root_offset_at(&self, pos: &MapPosition) -> u8 {
        let grid_position = self.grid_position(pos);
        let root_offset = self.inner.root_offset_at(&grid_position);
        let tile_size = self.inner.tile_size_at(&grid_position);
        return self.rotation.rotate_root_offset(root_offset, tile_size);
    }

    fn terrain_flags_at(&self, pos: &MapPosition) -> TerrainTypeFlags {
        return self.inner.terrain_flags_at(&self.grid_position(pos));
    }

    fn tile_size_at(&self, pos: &MapPosition) -> u8 {
        return self.inner.tile_size_at(&self.grid_position(pos));
    }

    fn random_at(&self, pos: &MapPosition) -> u8 {
        return self.inner.random_at(&self.grid_position(pos));
    }

    fn meadow_at(&self, pos: &MapPosition) -> u8 {
        return self.inner.meadow_at(&self.grid_position(pos));
    }

    fn scrub_at(&self, pos: &MapPosition) -> u8 {
        return self.inner.scrub_at(&self.grid_position(pos));
    }

    fn elevation_at(&self, pos: &MapPosition) -> u8 {
        return self.inner.elevation_at(&self.grid_position(pos));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::map_helper::map_accessor::MapAccessor;
    use crate::map_helper::map_position::MapPosition;
    use crate::map_helper::map_rotation::MapRotation;
    use crate::map_helper::map_rotation::RotatedMapAccessor;
    use crate::map_helper::position_iterator::for_each_position;
    use crate::map_helper::position_iterator::for_each_valid_position;
    use crate::map_helper::texture_calculator::calculate_texture_id;
    use crate::map_helper::visibility_calculator::calculate_visibility;
    use crate::prelude::MAX_MAP_SIZE;
    use crate::prelude::MapData;
    use crate::prelude::TerrainTypeFlag;
    use crate::prelude::TerrainTypeFlag::*;
    use crate::prelude::TerrainTypeFlags;

    pub(crate) const ALL_ROTATIONS: [MapRotation; 4] = [MapRotation::R0, MapRotation::R90, MapRotation::R180, MapRotation::R270];

    const SYNTHETIC_VALID_MAP_SIZE: u16 = MAX_MAP_SIZE as u16 - 4;

    #[test]
    fn r0_matches_inner_accessor() {
        let map = synthetic_map();
        let rotated = RotatedMapAccessor::new(&map, MapRotation::R0);

        for_each_position(|pos| {
            assert_eq!(rotated.root_offset_at(&pos), map.root_offset_at(&pos), "{pos:?}");
            assert_eq!(rotated.terrain_flags_at(&pos), map.terrain_flags_at(&pos), "{pos:?}");
            assert_eq!(rotated.tile_size_at(&pos), map.tile_size_at(&pos), "{pos:?}");
            assert_eq!(rotated.random_at(&pos), map.random_at(&pos), "{pos:?}");
            assert_eq!(rotated.meadow_at(&pos), map.meadow_at(&pos), "{pos:?}");
            assert_eq!(rotated.scrub_at(&pos), map.scrub_at(&pos), "{pos:?}");
            assert_eq!(rotated.elevation_at(&pos), map.elevation_at(&pos), "{pos:?}");
        });
    }

    #[test]
    fn view_and_grid_positions_round_trip() {
        for rotation in ALL_ROTATIONS {
            for_each_position(|pos| {
                assert_eq!(rotation.grid_position(&rotation.view_position(&pos)), pos, "{rotation:?}");
                assert_eq!(rotation.view_position(&rotation.grid_position(&pos)), pos, "{rotation:?}");
            });
        }
    }

    #[test]
    fn view_position_matches_convention() {
        let last = MAX_MAP_SIZE as u16 - 1;
        let grid = MapPosition::from_x_y(10, 20);

        assert_eq!(MapRotation::R0.view_position(&grid), MapPosition::from_x_y(10, 20));
        assert_eq!(MapRotation::R90.view_position(&grid), MapPosition::from_x_y(last - 20, 10));
        assert_eq!(MapRotation::R180.view_position(&grid), MapPosition::from_x_y(last - 10, last - 20));
        assert_eq!(MapRotation::R270.view_position(&grid), MapPosition::from_x_y(20, last - 10));
    }

    #[test]
    fn rotate_root_offset_turns_within_group() {
        // 3x3 group, offset (dx, dy) = (1, 0)
        let root_offset = 1;
        let tile_size = 2;

        assert_eq!(MapRotation::R0.rotate_root_offset(root_offset, tile_size), pack(1, 0));
        assert_eq!(MapRotation::R90.rotate_root_offset(root_offset, tile_size), pack(2, 1));
        assert_eq!(MapRotation::R180.rotate_root_offset(root_offset, tile_size), pack(1, 2));
        assert_eq!(MapRotation::R270.rotate_root_offset(root_offset, tile_size), pack(0, 1));
    }

    #[test]
    fn rotate_root_offset_keeps_single_tiles_and_high_bits() {
        for rotation in ALL_ROTATIONS {
            for root_offset in 0..=u8::MAX {
                assert_eq!(rotation.rotate_root_offset(root_offset, 0), root_offset);
                assert_eq!(rotation.rotate_root_offset(root_offset, 0x20), root_offset);
            }

            for tile_size in [0x01, 0x02, 0x21, 0x22] {
                let rotated = rotation.rotate_root_offset(0b1100_0000 | pack(1, 0), tile_size);
                assert_eq!(rotated & 0b1100_0000, 0b1100_0000);
            }
        }
    }

    #[test]
    fn rotate_root_offset_four_quarter_turns_round_trip() {
        for tile_size in [0x01, 0x02, 0x21, 0x22] {
            let last = tile_size & 0xf;
            for high_bits in [0, 0b0100_0000, 0b1100_0000] {
                for dx in 0..=last {
                    for dy in 0..=last {
                        let root_offset = high_bits | pack(dx, dy);
                        let mut rotated = root_offset;
                        for _ in 0..4 {
                            rotated = MapRotation::R90.rotate_root_offset(rotated, tile_size);
                        }
                        assert_eq!(rotated, root_offset, "tile_size {tile_size}, offset ({dx}, {dy})");
                    }
                }
            }
        }
    }

    #[test]
    fn rotated_accessor_matches_rotated_map_on_synthetic_map() {
        let map = synthetic_map();

        for rotation in ALL_ROTATIONS {
            assert_rotated_accessor_matches_rotated_map(&map, rotation, SYNTHETIC_VALID_MAP_SIZE, false);
        }
    }

    #[test]
    fn synthetic_map_is_sensitive_to_rotation() {
        let map = synthetic_map();
        let mut known_textures = 0;

        for_each_valid_position(SYNTHETIC_VALID_MAP_SIZE, |pos| {
            if calculate_texture_id(&map, &pos, false) != 0 {
                known_textures += 1;
            }
        });
        assert!(known_textures > 0);

        for rotation in [MapRotation::R90, MapRotation::R180, MapRotation::R270] {
            let rotated = RotatedMapAccessor::new(&map, rotation);
            let mut changed_textures = 0;
            let mut changed_visibility = 0;

            for_each_valid_position(SYNTHETIC_VALID_MAP_SIZE, |pos| {
                let view = rotation.view_position(&pos);
                if calculate_texture_id(&rotated, &view, false) != calculate_texture_id(&map, &pos, false) {
                    changed_textures += 1;
                }
                if calculate_visibility(&rotated, &view) != calculate_visibility(&map, &pos) {
                    changed_visibility += 1;
                }
            });

            assert!(changed_textures > 0, "{rotation:?}");
            assert!(changed_visibility > 0, "{rotation:?}");
        }
    }

    pub(crate) fn assert_rotated_accessor_matches_rotated_map(
        map: &MapData,
        rotation: MapRotation,
        valid_map_size: u16,
        is_tropical: bool,
    ) {
        let rotated_map = rotate_map(map, rotation);
        let rotated_accessor = RotatedMapAccessor::new(map, rotation);

        for_each_valid_position(valid_map_size, |pos| {
            let view = rotation.view_position(&pos);
            assert_eq!(
                calculate_texture_id(&rotated_accessor, &view, is_tropical),
                calculate_texture_id(&rotated_map, &view, is_tropical),
                "texture of grid {pos:?} at view {view:?} for {rotation:?}"
            );
            assert_eq!(
                calculate_visibility(&rotated_accessor, &view),
                calculate_visibility(&rotated_map, &view),
                "visibility of grid {pos:?} at view {view:?} for {rotation:?}"
            );
        });
    }

    /// Returns a copy of the map with every per-tile array moved to its view position.
    fn rotate_map(map: &MapData, rotation: MapRotation) -> MapData {
        let mut rotated = map.clone();

        for_each_position(|pos| {
            let from = pos.index();
            let to = rotation.view_position(&pos).index();

            rotated.sprite[to] = map.sprite[from];
            rotated.root_offset[to] = rotation.rotate_root_offset(map.root_offset[from], map.tile_size[from]);
            rotated.terrain[to] = map.terrain[from];
            rotated.tile_size[to] = map.tile_size[from];
            rotated.random[to] = map.random[from];
            rotated.constant_1_0x00[to] = map.constant_1_0x00[from];
            rotated.meadow[to] = map.meadow[from];
            rotated.constant_2_0xff[to] = map.constant_2_0xff[from];
            rotated.scrub[to] = map.scrub[from];
            rotated.elevation[to] = map.elevation[from];
            rotated.elevation_rotation[to] = map.elevation_rotation[from];
        });

        return rotated;
    }

    /// Builds a map with water edges, slopes, multi-tile groups, forest and road around the centre.
    fn synthetic_map() -> MapData {
        let mut map = MapData::default();

        for_each_position(|pos| {
            let i = pos.index();
            map.random[i] = (i.wrapping_mul(37) ^ (i >> 5)) as u8;
            map.meadow[i] = (i.wrapping_mul(13) % 120) as u8;
            map.scrub[i] = (i.wrapping_mul(7) % 100) as u8;
        });

        fill(&mut map, 100..106, 100..105, WaterShallow);
        fill(&mut map, 100..104, 105..106, Sand);
        fill(&mut map, 98..100, 100..103, Sand);
        fill(&mut map, 100..105, 125..131, Forest);
        fill(&mut map, 108..116, 110..111, Road);
        fill(&mut map, 115..116, 106..110, Road);
        fill(&mut map, 104..108, 114..116, Meadow);

        for x in 120..126 {
            for y in 100..104 {
                map.elevation[MapPosition::from_x_y(x, y).index()] = 1;
            }
        }
        fill(&mut map, 119..120, 100..104, Slope);
        fill(&mut map, 120..126, 104..105, Slope);

        add_group(&mut map, 110, 120, 2, Rock, 0);
        add_group(&mut map, 115, 120, 3, Rock, 0);
        add_group(&mut map, 110, 126, 2, Rock, 0b0100_0000);
        add_group(&mut map, 122, 120, 2, Slope, 0);
        for x in 121..125 {
            map.elevation[MapPosition::from_x_y(x, 119).index()] = 1;
        }

        return map;
    }

    fn fill(map: &mut MapData, xs: std::ops::Range<u16>, ys: std::ops::Range<u16>, terrain: TerrainTypeFlag) {
        for x in xs {
            for y in ys.clone() {
                map.terrain[MapPosition::from_x_y(x, y).index()] |= TerrainTypeFlags::from(terrain).0;
            }
        }
    }

    fn add_group(map: &mut MapData, min_x: u16, min_y: u16, size: u8, terrain: TerrainTypeFlag, high_bits: u8) {
        for dx in 0..size {
            for dy in 0..size {
                let i = MapPosition::from_x_y(min_x + dx as u16, min_y + dy as u16).index();
                map.terrain[i] |= TerrainTypeFlags::from(terrain).0;
                map.tile_size[i] = size - 1;
                map.root_offset[i] = high_bits | pack(dx, dy);
            }
        }
    }

    fn pack(dx: u8, dy: u8) -> u8 {
        return dx | (dy << 3);
    }
}

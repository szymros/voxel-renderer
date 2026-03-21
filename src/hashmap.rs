use glam::Vec3;

const HASH_MAP_STORAGE_SIZE: usize = 128;

fn pcg_hash(input: u32) -> u32 {
    let state = input.wrapping_mul(747796405u32).wrapping_add(2891336453u32);
    let word = ((state >> ((state >> 28u32) + 4u32)) ^ state).wrapping_mul(277803737u32);
    return (word >> 22u32) ^ word;
}

fn hash_vec3(key: Vec3) -> u32 {
    return pcg_hash((key.x as i32 as u32).wrapping_add(pcg_hash(
        (key.y as i32 as u32).wrapping_add(pcg_hash((key.z as i32 as u32))),
    )));
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuHashMap {
    pub storage: [u64; HASH_MAP_STORAGE_SIZE],
}

impl GpuHashMap {
    pub fn new() -> GpuHashMap {
        return GpuHashMap {
            storage: [0; HASH_MAP_STORAGE_SIZE],
        };
    }

    pub fn get(&self, key: Vec3) -> Option<u32> {
        let hash = hash_vec3(key);
        let idx = (hash % HASH_MAP_STORAGE_SIZE as u32) as usize;
        if self.storage[idx] != 0 {
            if self.storage[idx] as u32 ^ hash == 0 {
                return Some((self.storage[idx] >> 32) as u32);
            }
            let mut i = idx + 1;
            while idx < HASH_MAP_STORAGE_SIZE {
                if self.storage[i] == 0 {
                    return None;
                }
                if self.storage[i] as u32 ^ hash == 0 {
                    return Some((self.storage[idx] >> 32) as u32);
                }
                i += 1;
            }
        }
        return None;
    }

    pub fn insert_or_update(&mut self, key: Vec3, val: u32) {
        let hash = hash_vec3(key);
        let hashmap_entry = ((val as u64) << 32) | hash as u64;
        let idx = (hash % HASH_MAP_STORAGE_SIZE as u32) as usize;
        if self.storage[idx] != 0 {
            let mut i = idx + 1;
            while i < HASH_MAP_STORAGE_SIZE {
                if self.storage[i] == 0 {
                    self.storage[i] = hashmap_entry;
                    break;
                }
                if self.storage[i] as u32 ^ hash == 0 {
                    self.storage[i] = hashmap_entry;
                    break;
                }
                i += 1;
            }
            // no slots - scream, kick and bite
            // or something
        } else {
            self.storage[idx] = hashmap_entry;
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_hashmap() {
        let entries = vec![
            (Vec3::ZERO, 1),
            (Vec3::ONE, 2),
            (Vec3::Y, 3),
            (Vec3::X, 4),
            (Vec3::Z, 5),
            (Vec3::NEG_ONE, 6),
            (Vec3::new(1000.0, 0.0, 0.0), 6),
        ];
        let mut hashmap = GpuHashMap::new();
        for (pos, val) in entries.iter() {
            hashmap.insert_or_update(*pos, *val);
            let retrieved = hashmap.get(*pos).unwrap();
            assert!(retrieved == *val);
        }
    }
}

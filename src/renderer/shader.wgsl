//!include a;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

struct Globals{
    origin: vec4<f32>,
    front: vec4<f32>,
    up: vec4<f32>,
    right: vec4<f32>,
    res: vec4<f32>, // fuck alignment
}

@group(0)
@binding(0)
var<uniform> globals: Globals;

struct GridMap{
    grid: array<u32,512>,
    model: array<u32,64>,
    occ_mask: array<u32,2>,
    grid_occupancy: array<u32,16>

}

@group(1)
@binding(0)
var<storage,read> grid_map: GridMap;

struct Brick{
    occupancy_mask: array<u32,2>,
    child_indicies: array<u32,64>,
    is_leaf: u32,
    padding: u32
}

@group(2)
@binding(0)
var<storage,read> bricks: array<Brick>;

@group(3)
@binding(0)
var<storage,read> voxels: array<u32>;

fn xyz_to_idx(pos: vec3<f32>, stride: f32, max: f32) -> u32 {
    let v = pos.x + pos.y * stride  + pos.z * stride * stride;
    return u32(clamp(v, 0.0, max-1.0));
}

fn get_voxel(pos: vec3<f32>) -> u32 {
    var idx = u32(pos.x) + u32(pos.y) * 4  + u32(pos.z) * 16;
    let offset =  idx / 32;
    let value = (grid_map.occ_mask[offset] & (u32(1) << u32(idx%32))) != 0;
    return u32(value);
}

fn get_voxel_from_mask(pos: vec3<f32>, mask: array<u32,2>)->u32{
    var idx = u32(pos.x) + u32(pos.y) * 4  + u32(pos.z) * 16;
    let offset =  idx / 32;
    let value = (mask[offset] & (u32(1) << u32(idx%32))) != 0;
    return u32(value);
}

fn step_mask(side_dist: vec3<f32>) -> vec3<bool>{
    let m = side_dist.xyz <= min(side_dist.yzx, side_dist.zxy);
    let mask = vec3<bool>(
        m.x && !m.z, 
        m.y && !m.x, 
        !(m.x || m.y)
    );
    return mask;
}

struct HitRecord{
    color: vec3<f32>,
    pos: vec3<f32>,
    normal: vec3<f32>,
    hit: bool
}



fn get_brick(pos: vec3<f32>)-> u32 {
    let idx = u32(pos.x) + u32(pos.y) * 8 + u32(pos.z) * 64;
    let idx_offset = idx / 32;
    let a = grid_map.grid_occupancy[idx_offset] & (u32(1) << u32(idx%32));
    if a > 0 {
    return 1;
    } else {
    return 0;
    }
}


fn dda(origin: vec3<f32>, dir: vec3<f32>) -> HitRecord{
    var map_pos = floor(origin + 0.001);
    let step = sign(dir);
    var mask = vec3<bool>(false, false, false);
    let delta_dist = abs(1.0 / dir);
    var side_dist =
        (sign(dir) * (map_pos - origin) + (sign(dir) * 0.5) + 0.5) * delta_dist;
    for (var i: i32 = 0; i < 64; i++){
        let idx = xyz_to_idx(map_pos, 8.0, 512.0);
        if get_brick(map_pos) > 0 {
            let t_min = ((map_pos - origin) + 0.5 - step * 0.5) * (1.0 /dir);
            let t = max(t_min.x,max(t_min.y,t_min.z)) + 0.0001;
            let intersect_point = origin + dir * t;
            let brick_space_cord = (intersect_point - map_pos) * 4.0;
            let brick_index = grid_map.grid[idx];
            let hit_inner = dda_inner_brick(brick_space_cord, dir,mask,brick_index);
            if hit_inner.hit{
              return hit_inner;
            }
        }
        mask = step_mask(side_dist);
        side_dist += vec3<f32>(mask) * delta_dist;
        map_pos += vec3<f32>(mask) * step;
        if map_pos.x > 8.0 || map_pos.y > 8.0 || map_pos.z > 8.0  || map_pos.x < 0.0 || map_pos.y < 0.0 || map_pos.z < 0.0{
            break;
        }
    }
    var hit_record: HitRecord;
    return hit_record;
}



fn dda_inner_brick(r_origin: vec3<f32>, dir:vec3<f32>,last_mask:vec3<bool>,brick_index:u32)->HitRecord{
  let brick = bricks[brick_index];
  let origin = clamp(r_origin,vec3<f32>(0.000,0.000,0.000),vec3<f32>(3.9999,3.9999,3.9999));
  var mask = last_mask;
  var map_pos = floor(origin);
  let step = sign(dir);
  let delta_dist = abs(1.0 / dir);
  var side_dist =
      (sign(dir) * (map_pos - origin) + (sign(dir) * 0.5) + 0.5) * delta_dist;
  var hit_record: HitRecord;

  while true {
    let idx = xyz_to_idx(map_pos,4.0,64.0);

    if get_voxel_from_mask(map_pos,brick.occupancy_mask) > 0 {
        hit_record.pos = map_pos;
        hit_record.normal =  -step * vec3<f32>(mask);
        hit_record.hit = true;
        let brick_id = brick.child_indicies[idx];
      if bricks[brick_id].is_leaf > 0 {
        let t_min = ((map_pos - origin) + 0.5 - step * 0.5) * (1.0 /dir);
        let t = max(t_min.x,max(t_min.y,t_min.z)) + 0.0001;
        let intersect_point = origin + dir * t;
        let brick_space_cord = (intersect_point - map_pos) * 4.0;
        let hit_inner = dda_inner_voxel(brick_space_cord, dir,mask,brick_id);
        if hit_inner.hit{
          return hit_inner;
        }
      }
      else {
        hit_record.color = vec3<f32>(1.0,0.0,0.0);
      }
        return hit_record;
    }

    mask = step_mask(side_dist);
    side_dist += vec3<f32>(mask) * delta_dist;
    map_pos += vec3<f32>(mask) * step;

    if map_pos.x > 3.0 || map_pos.y > 3.0 || map_pos.z > 3.0 {
        break;
    }
    if map_pos.x < 0.0 || map_pos.y < 0.0 || map_pos.z < 0.0 {
        break;
    }
  }
  return hit_record;
}


fn dda_inner_voxel(r_origin: vec3<f32>, dir:vec3<f32>,last_mask:vec3<bool>,brick_index:u32)->HitRecord{
  let brick = bricks[brick_index];
  let origin = clamp(r_origin,vec3<f32>(0.000,0.000,0.000),vec3<f32>(3.9999,3.9999,3.9999));
  var mask = last_mask;
  var map_pos = floor(origin);
  let step = sign(dir);
  let delta_dist = abs(1.0 / dir);
  var side_dist =
      (sign(dir) * (map_pos - origin) + (sign(dir) * 0.5) + 0.5) * delta_dist;
  var hit_record: HitRecord;

  while true {
    let idx = xyz_to_idx(map_pos,4.0,64.0);

    if get_voxel_from_mask(map_pos,brick.occupancy_mask) > 0 {
        hit_record.pos = map_pos;
        hit_record.normal =  -step * vec3<f32>(mask);
        hit_record.color = vec3<f32>(0.0,1.0,0.0);
        hit_record.hit = true;
        return hit_record;
    }

    mask = step_mask(side_dist);
    side_dist += vec3<f32>(mask) * delta_dist;
    map_pos += vec3<f32>(mask) * step;

    if map_pos.x > 3.0 || map_pos.y > 3.0 || map_pos.z > 3.0 {
        break;
    }
    if map_pos.x < 0.0 || map_pos.y < 0.0 || map_pos.z < 0.0 {
        break;
    }
  }
  return hit_record;
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;

    // fullscreen triangle 
    let pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>( 3.0,  1.0),
        vec2<f32>(-1.0,  1.0),
    );
    out.position = vec4<f32>(pos[vertex_index], 0.0, 1.0);

    // convert clip-space → UV
    out.uv = out.position.xy * 0.5 + vec2<f32>(0.5);
    return out;
}
@fragment
fn fs_main(v_in: VertexOutput) -> @location(0) vec4<f32> {
    var screen_pos = (v_in.uv * 2.0 - 1.0);
    screen_pos.x *= globals.res.x;
    let dir = normalize(globals.front + globals.up * screen_pos.y + globals.right * screen_pos.x) + 0.00001;
    let ray_origin = globals.origin;
    let hit = dda(ray_origin.xyz,dir.xyz);
    let light_pos = vec3<f32>(8.0,8.0,8.0);
    let to_light = normalize(light_pos - hit.pos);
    let diffuse = max(dot(hit.normal, to_light),0.0) * 0.5;
    let ambient = hit.color * 0.1;
    let color = ambient + diffuse;
    return vec4<f32>(color,1.0);
}


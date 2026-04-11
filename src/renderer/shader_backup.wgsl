struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

struct Globals{
  origin: vec4<f32>,
  front: vec4<f32>,
  up: vec4<f32>,
  right: vec4<f32>,
  aspect_ratio: f32,
  chunk_render_distance: f32,
  world_buffer_origin_offset: vec4<f32>  
}

@group(0)
@binding(0)
var<uniform> globals: Globals;

struct Brick{
  occupancy_mask: array<u32,2>,
  child_indicies: array<u32,64>,
  is_leaf: u32,
  padding: u32
}

@group(1)
@binding(0)
var<storage,read> map: array<u32>;

@group(1)
@binding(1)
var<storage,read> bricks: array<Brick>;



struct PalleteEntry {
    color: array<u32,3>,
    tex_coords: array<u32,2>
};

@group(2)
@binding(0)
var<storage,read> pallete: array<PalleteEntry>;


fn xyz_to_idx(map_pos: vec3<f32>, stride: f32, max: f32) -> u32 {
    let pos = map_pos % stride;
    let v = pos.x + pos.y * stride  + pos.z * stride * stride;
    return u32(clamp(v, 0.0, max-1.0));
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
    hit: bool,
    pallete_index: u32
}


fn calc_intersect(map_pos: vec3<f32>, origin: vec3<f32>, dir: vec3<f32>, step: vec3<f32>)-> vec3<f32> {
    let t_min = ((map_pos - origin) + 0.5 - step * 0.5) * (1.0 /dir);
    let t = max(t_min.x, max(t_min.y, t_min.z)) + 0.0001;
    let intersect = origin + dir * t;
    var u = (intersect - map_pos);
    return u;
}

struct DDAInstance{
  step: vec3<f32>,
  delta_dist: vec3<f32>,
  side_dist: vec3<f32>,
}

fn init_dda(origin: vec3<f32>, map_pos: vec3<f32>, dir: vec3<f32>)-> DDAInstance {
    let step = sign(dir);
    let delta_dist = abs(1.0 / dir);
    let side_dist =
        (step * (map_pos - origin) + (step * 0.5) + 0.5) * delta_dist;
    return DDAInstance(step, delta_dist, side_dist);
}


struct State {
    dda: DDAInstance,
    brick: Brick,
    map_pos: vec3<f32>,
    origin: vec3<f32>,
}

fn init_state(initial_origin: vec3<f32>, dir: vec3<f32>, brick: Brick) -> State {
    let origin = clamp(initial_origin, vec3<f32>(0.0001), vec3<f32>(3.9999));
    let map_pos = floor(origin);
    return State(
        init_dda(origin, map_pos, dir),
        brick,
        map_pos,
        origin,
    );
}

fn trace_brick(initial_origin: vec3<f32>, dir: vec3<f32>, initial_brick: Brick, brick_buffer_offset: u32, max_levels: u32) -> HitRecord{
    var mask = vec3<bool>(false);
    var state = init_state(initial_origin, dir, initial_brick);
    var hit_record: HitRecord;
    var stack: array<State, 5>;
    var stack_pos = -1;

    for (var i: i32 = 0; i < 64; i++){
        if any(state.map_pos > vec3<f32>(3.0)) || any(state.map_pos < vec3<f32>(0.0)) || (state.brick.occupancy_mask[0] == 0 && state.brick.occupancy_mask[1] == 0) {
            if stack_pos >= 0 {
                state = stack[stack_pos];
                stack_pos -= 1;
            } else {
                break;
            }
        } else if get_voxel_from_mask(state.map_pos, state.brick.occupancy_mask) > 0 {
            if state.brick.is_leaf == 0 { 
                hit_record.color += vec3<f32>(0.1);
                stack_pos += 1;
                stack[stack_pos] = state;
                let intersect = calc_intersect(state.map_pos, state.origin, dir, state.dda.step) * 4.0;
                let child_origin = clamp(intersect, vec3<f32>(0.00001), vec3<f32>(3.99999));
                let idx = xyz_to_idx(state.map_pos, 4.0, 64.0);
                let child_brick_index = brick_buffer_offset + state.brick.child_indicies[idx];
                state = init_state(child_origin, dir, bricks[child_brick_index]);
                continue;
            } else {
                hit_record.pos = state.map_pos;
                hit_record.normal =  -state.dda.step * vec3<f32>(mask);
                hit_record.hit = true;
                hit_record.color = vec3<f32>(0.0,1.0,0.0);
                let idx = xyz_to_idx(state.map_pos, 4.0, 64.0);
                hit_record.pallete_index = state.brick.child_indicies[idx];
                return hit_record;
            }
        }
        mask = step_mask(state.dda.side_dist);
        state.dda.side_dist += vec3<f32>(mask) * state.dda.delta_dist;
        state.map_pos += vec3<f32>(mask) * state.dda.step;

    }
    return hit_record;
}

fn trace_map(camera_origin: vec3<f32>, dir: vec3<f32>) -> HitRecord{
    let map_size = globals.chunk_render_distance;
    let origin = camera_origin - globals.world_buffer_origin_offset.xyz;
    var map_pos = floor(origin);
    var dda = init_dda(origin, map_pos, dir);
    var mask = vec3<bool>(false);
    var hit_record: HitRecord;

    // find initial chunk 
    let initial_chunk_pos = origin / 4.0;
    let chunk_local_coordiantes = (origin - map_pos) * 4.0;

    for (var i: i32 = 0; i < 64; i++){
        if any(map_pos >= vec3<f32>(map_size)) || any(map_pos < vec3<f32>(0.0)){
            break;
        }
        let brick_idx = map_pos.x +
                        map_pos.y * map_size +
                        map_pos.z * map_size * map_size;

        let brick_buffer_offset = map[u32(brick_idx)];
        let brick = bricks[brick_buffer_offset];
        if brick.occupancy_mask[0] != 0 || brick.occupancy_mask[1] != 0 {
            var intersect: vec3<f32>;
            if i == 0 {
              intersect = origin - map_pos;
            } else {
             intersect = calc_intersect(map_pos, origin, dir, dda.step);
            }
            hit_record = trace_brick(intersect, dir, brick, brick_buffer_offset + 1, 4);
            if hit_record.hit {
            hit_record.color = intersect;
            return hit_record;
         } 
        }
        mask = step_mask(dda.side_dist);
        dda.side_dist += vec3<f32>(mask) * dda.delta_dist;
        map_pos += vec3<f32>(mask) * dda.step;
    }
    return hit_record;
}


fn trace_map_chunked(camera_origin: vec3<f32>, dir: vec3<f32>) -> HitRecord{
    let map_size = globals.chunk_render_distance;
    let origin = camera_origin - globals.world_buffer_origin_offset.xyz * 4.0;
    var map_pos = floor(origin);
    var chunk_pos = map_pos / 4.0;
    var dda = init_dda(origin, map_pos, dir);
    var mask = vec3<bool>(false);
    var hit_record: HitRecord;


    for (var i: i32 = 0; i < 64; i++){
        if any(map_pos >= vec3<f32>(map_size*4.0)) || any(map_pos < vec3<f32>(0.0)){
            break;
        }
        // get current chunk
        let chunk_idx = chunk_pos.x +
                        chunk_pos.y * map_size +
                        chunk_pos.z * map_size * map_size;

        let brick_buffer_offset = map[u32(chunk_idx)];
        let chunk = bricks[brick_buffer_offset];
        if chunk.occupancy_mask[0] != 0 || chunk.occupancy_mask[1] != 0 {
            let brick_local_coords = chunk_pos - floor(map_pos / 4.0);
            let brick_idx = brick_local_coords.x +
                            brick_local_coords.y * 4 +
                            brick_local_coords.z * 16;
            let brick = bricks[brick_buffer_offset + chunk.child_indicies[u32(brick_idx)]];
            if chunk.occupancy_mask[0] != 0 || chunk.occupancy_mask[1] != 0 {
                var intersect: vec3<f32>;
                if i == 0 {
                    intersect = origin - map_pos;
                } else {
                    intersect = calc_intersect(map_pos, origin, dir, dda.step);
                }
                hit_record = trace_brick(intersect, dir, brick, brick_buffer_offset + 1, 4);
                if hit_record.hit {
                    hit_record.color = intersect;
                    return hit_record;
                } 
            }
        }
        mask = step_mask(dda.side_dist);
        dda.side_dist += vec3<f32>(mask) * dda.delta_dist;
        map_pos += vec3<f32>(mask) * dda.step;
        chunk_pos = map_pos / 4.0;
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
    screen_pos.x *= globals.aspect_ratio;
    let dir = normalize(globals.front + globals.up * screen_pos.y + globals.right * screen_pos.x);
    var hit = trace_map(globals.origin.xyz, dir.xyz);
    let pallete_entry = pallete[hit.pallete_index];
    hit.color = vec3<f32>(f32( pallete_entry.color[0] ), f32( pallete_entry.color[1] ), f32( pallete_entry.color[2] )) / 255.0;
    let light_pos = vec3<f32>(8.0, 8.0, 8.0);
    let to_light = normalize(light_pos - hit.pos);
    let diffuse = max(dot(hit.normal, to_light), 0.0) * 0.2;
    let ambient = hit.color * 0.1;
    let color = ambient + diffuse;
    return vec4<f32>(color, 1.0);
}


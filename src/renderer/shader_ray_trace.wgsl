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



fn intersect_exit(pos: vec3<f32>, bbox_min: vec3<f32>, dir: vec3<f32>, inv_dir: vec3<f32>, scale: f32) -> f32{
    // if 0.0 < dir then 1.0 else 0.0
    let side_pos = bbox_min + step(vec3<f32>(0.0), dir) * scale;
    let t = (side_pos - pos) * inv_dir;
    let tmax = min(t.x, min(t.y, t.z)) + 0.0001;
    return tmax;
}

fn trace_brick_marched(initial_origin: vec3<f32>, dir: vec3<f32>, initial_brick: Brick, brick_buffer_offset: u32, max_levels: u32) -> HitRecord{
    var hit_record: HitRecord;

    for (var i: i32 = 0; i < 64; i++){
        //let current_brick_idx = initial_origin
    }
    return hit_record;
}
// go down until found empty or leaf
// check if hit
// march forward
// check if out of bounds
// if out of bounds advance up
fn get_cell_idx(pos: vec3<f32>, scale_exp: u32) -> u32{ 
    let cell_pos = ((bitcast<vec3<u32>>(pos)) << vec3<u32>(scale_exp)) & vec3<u32>(3);
    let idx = cell_pos.x + cell_pos.y * 4 + cell_pos.z * 16;
    return idx;
}

fn get_floor_scale(pos: vec3<f32>, scale_exp: u32)-> vec3<f32> {
    let mask = ~0u << scale_exp;
    return bitcast<vec3<f32>>(bitcast<vec3<u32>>(pos) & vec3<u32>(mask));
}

fn ray_trace(initial_origin: vec3<f32>, dir: vec3<f32>, initial_brick: Brick, brick_buffer_offset: u32, max_levels: u32){
    var scale_exp = 21u;
    var current_brick = initial_brick;
    var child_idx = get_cell_idx(initial_origin, scale_exp);

    for (var i: i32 = 0; i < 64; i++){
        let child = bricks[brick_buffer_offset + current_brick.child_indicies[child_idx]];
        while child.is_leaf != 1  && ((child.occupancy_mask[0] | child.occupancy_mask[1]) != 0){
            scale_exp -= 2;
        }
        if (child.occupancy_mask[0] & child.occupancy_mask[1]) !=0 {
        }
        //let current_brick_idx = initial_origin
    }
}

fn trace_brick(initial_origin: vec3<f32>, dir: vec3<f32>, initial_brick: Brick, brick_buffer_offset: u32, max_levels: u32) -> HitRecord{
    var mask = vec3<bool>(false);
    var state = init_state(initial_origin, dir, initial_brick);
    var scale = 0.25;
    var hit_record: HitRecord;
    var stack: array<State, 5>;
    var stack_pos = -1;
    var bit_offset: u32 = 21; // 0.25 in f32 mantisa offset

    for (var i: i32 = 0; i < 64; i++){
        while state.brick.is_leaf != 1 || (state.brick.occupancy_mask[0] == 0 && state.brick.occupancy_mask[1] == 0){
            bit_offset -= 2;
            scale = scale / 4;
            let child_origin = (state.origin - state.map_pos) * 4.0;
            let idx = (i32(child_origin.x) & 3) + i32(child_origin.y * 4) + i32(child_origin.z * 16);
            let child_brick = bricks[brick_buffer_offset + state.brick.child_indicies[idx]];
            stack_pos += 1;
            stack[stack_pos] = state;
            state = init_state(child_origin, dir, child_brick);
        }  
        if get_voxel_from_mask(state.map_pos, state.brick.occupancy_mask) > 0{
        }
        if any(state.map_pos > vec3<f32>(3.0)) || any(state.map_pos < vec3<f32>(0.0))  {
            if stack_pos >= 0 {
                state = stack[stack_pos];
                stack_pos -= 1;
            } else {
                return hit_record;
            }
        } else if get_voxel_from_mask(state.map_pos, state.brick.occupancy_mask) > 0 {
            if state.brick.is_leaf == 0 { 
                hit_record.color += vec3<f32>(0.1);
                stack_pos += 1;
                stack[stack_pos] = state;
                var intersect = calc_intersect(state.map_pos, state.origin, dir, state.dda.step) * 4.0;
                let child_origin = clamp(intersect, vec3<f32>(0.00001), vec3<f32>(3.99999));
                let idx = xyz_to_idx(state.map_pos, 4.0, 64.0);
                let child_brick = bricks[brick_buffer_offset + state.brick.child_indicies[idx]];
                if (child_brick.occupancy_mask[0] == 0 && child_brick.occupancy_mask[1] == 0) {
                    mask = step_mask(state.dda.side_dist);
                    state.dda.side_dist += vec3<f32>(mask) * state.dda.delta_dist;
                    state.map_pos += vec3<f32>(mask) * state.dda.step;
                    continue;
                } 
                state = init_state(child_origin, dir, child_brick);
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
    var hit_record: HitRecord;
    let inv_dir = 1.0 / dir;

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
            hit_record.color = vec3<f32>(1.0,0.0,0.0);
            return hit_record;
//            var intersect = calc_intersect(map_pos, origin, dir, dda.step);
//            if all(floor(origin) == map_pos) {
//                intersect = origin - map_pos;
//            }
//            hit_record = trace_brick(intersect, dir, brick, brick_buffer_offset + 1, 4);
//            if hit_record.hit {
//            hit_record.color = intersect;
//            return hit_record;
//         } 
        }
        let t = intersect_exit(origin,floor(map_pos),dir,inv_dir, 1.0);
        map_pos = floor(origin + t*dir);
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
    //hit.color = vec3<f32>(f32( pallete_entry.color[0] ), f32( pallete_entry.color[1] ), f32( pallete_entry.color[2] )) / 255.0;
    let light_pos = vec3<f32>(8.0, 8.0, 8.0);
    let to_light = normalize(light_pos - hit.pos);
    let diffuse = max(dot(hit.normal, to_light), 0.0) * 0.2;
    let ambient = hit.color * 0.1;
    let color = ambient + diffuse;
    return vec4<f32>(color, 1.0);
}


use glam::{Quat, Vec2, Vec3, Vec4, Vec4Swizzles};

#[derive(Copy, Clone, Debug)]
pub struct Camera {
    pub origin: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
    pub right: Vec3,
    pub pitch: f32,
    pub yaw: f32,
    pub velocity: Vec3,
    pub acceleration: f32,
}

pub enum Dir {
    Forward,
    Back,
    Left,
    Right,
    Up,
    Down,
}

impl Camera {
    pub fn new(origin: Vec3) -> Camera {
        let forward = Vec3::Z;
        let right = forward.cross(Vec3::Y);
        let up = right.cross(forward);
        return Camera {
            origin,
            forward,
            up,
            right,
            velocity: Vec3::ZERO,
            acceleration: 25.0,
            pitch: 0.0,
            yaw: 0.0,
        };
    }

    pub fn update(&mut self, delta_time: f32) {
        self.velocity = self.velocity.lerp(Vec3::ZERO, 2.0 * delta_time);
        if self.velocity.length_squared() < 0.001 {
            self.velocity = Vec3::ZERO;
        }
        if self.velocity != Vec3::ZERO {
            self.origin += self.velocity * delta_time;
        }
    }

    pub fn move_camera(&mut self, dir: Dir, delta_time: f32) {
        let mut dir_vec = Vec3::ZERO;
        match dir {
            Dir::Forward => dir_vec += self.forward,
            Dir::Back => dir_vec += -self.forward,
            Dir::Left => dir_vec += -self.right,
            Dir::Right => dir_vec += self.right,
            Dir::Up => dir_vec += Vec3::Y,
            Dir::Down => dir_vec += Vec3::NEG_Y,
        };
        let accel_vec = dir_vec.normalize() * self.acceleration;
        self.velocity += accel_vec * delta_time;
    }

    pub fn rotate(&mut self, mouse_delta: Vec2) {
        // senitivity
        let mouse_delta = mouse_delta * 0.005;

        self.yaw -= mouse_delta.x;
        self.pitch += mouse_delta.y;

        let yaw_rot = Quat::from_axis_angle(Vec3::Y, self.yaw);
        let pitch_rot = Quat::from_axis_angle(Vec3::X, self.pitch);
        let total_rot = yaw_rot * pitch_rot;

        self.forward = (total_rot * Vec3::Z).normalize();
        self.right = self.forward.cross(Vec3::Y).normalize();
        self.up = self.right.cross(self.forward);
    }
}

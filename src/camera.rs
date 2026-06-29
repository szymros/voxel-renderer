use std::time::Duration;

use glam::{IVec3, Quat, Vec2, Vec3, Vec4, Vec4Swizzles};
use winit::keyboard::{
    self, Key,
    KeyCode::{self, KeyS},
};

use crate::{camera, input::InputState};

const PITCH_LIMIT: f32 = 1.54;

#[derive(Copy, Clone, Debug)]
pub struct Camera {
    pub origin: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
    pub right: Vec3,
    pub pitch: f32,
    pub yaw: f32,
    pub velocity: Vec3,
}

impl Camera {
    pub fn new(origin: Vec3) -> Camera {
        let forward = Vec3::Z;
        let right = Vec3::Y.cross(forward);
        let up = forward.cross(right);
        return Camera {
            origin,
            forward,
            up,
            right,
            velocity: Vec3::ZERO,
            pitch: 0.0,
            yaw: 0.0,
        };
    }

    pub fn recalculate_basis(&mut self) {
        let yaw_rot = Quat::from_axis_angle(Vec3::Y, self.yaw);
        let pitch_rot = Quat::from_axis_angle(Vec3::X, self.pitch);
        let total_rot = yaw_rot * pitch_rot;

        self.forward = (total_rot * Vec3::Z).normalize();
        self.right = Vec3::Y.cross(self.forward).normalize();
        self.up = self.forward.cross(self.right);
    }
}

fn lerp(start: f32, end: f32, t: f32) -> f32 {
    return start + (end - start) * t;
}

pub struct CameraController {
    previous_state: Camera,
    acceleration: f32,
    deacceleration: f32,
    max_speed: f32,
    mouse_senitivity: f32,
}

impl CameraController {
    pub fn new(camera: Camera) -> CameraController {
        return CameraController {
            previous_state: camera,
            acceleration: 50.0,
            deacceleration: 20.0,
            max_speed: 5.0,
            mouse_senitivity: 0.005,
        };
    }

    pub fn rotate(camera: &mut Camera, mouse_delta: (f64, f64), mouse_sens: f32) {
        camera.yaw += mouse_delta.0 as f32 * mouse_sens;
        camera.pitch += mouse_delta.1 as f32 * mouse_sens;
        camera.pitch = camera.pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
        let yaw_rot = Quat::from_axis_angle(Vec3::Y, camera.yaw);
        let pitch_rot = Quat::from_axis_angle(Vec3::X, camera.pitch);
        let total_rot = yaw_rot * pitch_rot;
        camera.forward = (total_rot * Vec3::Z).normalize();
        camera.right = Vec3::Y.cross(camera.forward).normalize();
        camera.up = camera.forward.cross(camera.right);
    }

    pub fn update_camera(
        &mut self,
        camera: &mut Camera,
        input_state: &InputState,
        delta_time: f32,
    ) {
        self.previous_state = camera.clone();
        CameraController::rotate(camera, input_state.mouse_delta, self.mouse_senitivity);
        let mut dir = Vec3::ZERO;
        if input_state.held.contains(&KeyCode::KeyW) {
            dir += camera.forward;
        };
        if input_state.held.contains(&KeyCode::KeyS) {
            dir += -camera.forward;
        };
        if input_state.held.contains(&KeyCode::KeyA) {
            dir += -camera.right
        };
        if input_state.held.contains(&KeyCode::KeyD) {
            dir += camera.right
        };
        dir = dir.normalize_or_zero();
        let target_velocity = dir * self.max_speed;
        let rate = if dir != Vec3::ZERO {
            self.acceleration
        } else {
            self.deacceleration
        };

        let mut velocity = camera.velocity.lerp(target_velocity, delta_time * rate);
        if velocity.length_squared() < 0.001 {
            velocity = Vec3::ZERO;
        }
        camera.velocity = velocity;
        camera.origin += camera.velocity * delta_time;
    }

    pub fn interpolate(&self, current_state: &Camera, time_alpha: f32) -> Camera {
        let mut interpolated = self.previous_state.clone();
        interpolated.origin = interpolated.origin.lerp(current_state.origin, time_alpha);
        interpolated.velocity = interpolated
            .velocity
            .lerp(current_state.velocity, time_alpha);
        interpolated.pitch = lerp(interpolated.pitch, current_state.pitch, time_alpha);
        interpolated.yaw = lerp(interpolated.yaw, current_state.yaw, time_alpha);
        interpolated.recalculate_basis();
        return interpolated;
    }
}

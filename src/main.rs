mod camera;
mod hashmap;
mod renderer;
mod state;
mod voxel;
mod model;
use glam::Vec2;
use std::{sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, KeyEvent, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

use crate::{camera::Dir, state::State};

#[derive(Default)]
struct App {
    state: Option<State>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_inner_size(PhysicalSize::new(1600, 1200))
                        .with_title("hello")
                        .with_visible(true),
                )
                .unwrap(),
        );
        window.set_cursor_visible(false);
        window.set_cursor_grab(winit::window::CursorGrabMode::Confined).unwrap();
        let state = pollster::block_on(State::new(window.clone()));
        self.state = Some(state);
    }

    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        let state = self.state.as_mut().unwrap();
        let delta_time = state.last_updated.elapsed().as_secs_f32();
        state.camera.update(delta_time as f32);
        state.last_updated = Instant::now();
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                state.render();
                state.window.request_redraw();
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => match logical_key.as_ref() {
                winit::keyboard::Key::Character("q") => {

                state.camera.rotate(Vec2::new(-1.0 as f32, 0.0 as f32));
                state.globals.update_camera(&state.camera);
                state
                    .render_context
                    .bind_manager
                    .update_binding(state.globals, &state.render_context.queue);
                }
                winit::keyboard::Key::Character("e") => {
                state.camera.rotate(Vec2::new(1.0 as f32, 0.0 as f32));
                state.globals.update_camera(&state.camera);
                state
                    .render_context
                    .bind_manager
                    .update_binding(state.globals, &state.render_context.queue);
                }
                winit::keyboard::Key::Character("w") => {
                    state.camera.move_camera(Dir::Forward, delta_time as f32);
                    state.globals.update_camera(&state.camera);
                    
                    state
                        .render_context
                        .bind_manager
                        .update_binding(state.globals, &state.render_context.queue);
                }
                winit::keyboard::Key::Character("a") => {
                    state.camera.move_camera(Dir::Left, delta_time as f32);
                    state.globals.update_camera(&state.camera);
                    state
                        .render_context
                        .bind_manager
                        .update_binding(state.globals, &state.render_context.queue);
                }
                winit::keyboard::Key::Character("s") => {
                    state.camera.move_camera(Dir::Back, delta_time as f32);
                    state.globals.update_camera(&state.camera);
                    state
                        .render_context
                        .bind_manager
                        .update_binding(state.globals, &state.render_context.queue);
                }
                winit::keyboard::Key::Character("d") => {
                    state.camera.move_camera(Dir::Right, delta_time as f32);
                    state.globals.update_camera(&state.camera);
                    state
                        .render_context
                        .bind_manager
                        .update_binding(state.globals, &state.render_context.queue);
                }
                winit::keyboard::Key::Character("z") => {
                    state.camera.move_camera(Dir::Up, delta_time as f32);
                    state.globals.update_camera(&state.camera);
                    state
                        .render_context
                        .bind_manager
                        .update_binding(state.globals, &state.render_context.queue);
                }
                winit::keyboard::Key::Character("x") => {
                    state.camera.move_camera(Dir::Down, delta_time as f32);
                    state.globals.update_camera(&state.camera);
                    state
                        .render_context
                        .bind_manager
                        .update_binding(state.globals, &state.render_context.queue);
                }
                _ => (),
            },
            _ => (),
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &winit::event_loop::ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        let state = self.state.as_mut().unwrap();
        match event {
            winit::event::DeviceEvent::MouseMotion { delta } => {
                state.camera.rotate(Vec2::new(delta.0 as f32, delta.1 as f32));
                state.globals.update_camera(&state.camera);
                state
                    .render_context
                    .bind_manager
                    .update_binding(state.globals, &state.render_context.queue);
            }
            _ => (),
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().unwrap();
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::default();
    let _ = event_loop.run_app(&mut app);
}

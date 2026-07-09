use std::collections::HashSet;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

pub struct InputState {
    pub held: HashSet<KeyCode>,
    pub pressed: HashSet<KeyCode>,
    pub released: HashSet<KeyCode>,
    pub mouse_delta: (f64, f64),
    pub mouse_buttons: HashSet<MouseButton>,
}

impl InputState {
    pub fn new() -> InputState {
        return InputState {
            held: HashSet::new(),
            pressed: HashSet::new(),
            released: HashSet::new(),
            mouse_delta: (0.0, 0.0),
            mouse_buttons: HashSet::new(),
        };
    }

    pub fn clear(&mut self) {
        self.pressed.clear();
        self.released.clear();
        self.mouse_buttons.clear();
        self.mouse_delta = (0.0, 0.0);
    }

    pub fn key_pressed(&mut self, key: KeyCode) {
        self.held.insert(key.clone());
        self.pressed.insert(key);
    }

    pub fn key_released(&mut self, key: KeyCode) {
        self.held.remove(&key);
        self.released.insert(key);
    }

    pub fn mouse_moved(&mut self, delta: (f64, f64)) {
        self.mouse_delta.0 += delta.0;
        self.mouse_delta.1 += delta.1;
    }

    pub fn mouse_pressed(&mut self, button: MouseButton) {
        self.mouse_buttons.insert(button);
    }

    pub fn mouse_released(&mut self, button: MouseButton) {
        self.mouse_buttons.remove(&button);
    }
}



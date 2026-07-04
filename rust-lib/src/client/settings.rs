use std::sync::atomic::{AtomicBool, Ordering};

use crate::kawtn_print;
use godot::prelude::*;

#[derive(GodotClass, Debug)]
#[class(singleton)]
pub struct Settings {
    base: Base<Object>,

    ip_addr: GString,
    ip_connected: AtomicBool,
    pid: u64,
}

#[godot_api]
impl IObject for Settings {
    fn init(base: Base<Object>) -> Self {
        kawtn_print!("player settings load");

        Self {
            base,
            ip_addr: GString::new(),
            ip_connected: AtomicBool::new(false),
            pid: u64::MAX
        }
    }
}

#[godot_api]
impl Settings {
    #[signal]
    fn setting_changed(key: GString, value: Variant);

    fn emit_chaned(&mut self, key: &str, value: Variant) {
        let key_gstring = GString::from(key);
        self.base_mut()
            .emit_signal("setting_changed", &[key_gstring.to_variant(), value]);
    }

    pub fn get_ip_addr(&self) -> GString {
        self.ip_addr.clone()
    }

    pub fn set_ip_addr(&mut self, v: GString) {
        if self.ip_addr == v {
            return;
        }

        self.ip_addr = v.clone();
        self.emit_chaned("ip_addr", v.to_variant());
    }

    pub fn get_ip_connected(&self) -> bool {
        self.ip_connected.load(Ordering::Acquire)
    }

    pub fn set_ip_connected(&mut self, v: bool) {
        if self.get_ip_connected() == v {
            return;
        }

        self.ip_connected.store(v, Ordering::Release);
        self.emit_chaned("ip_connected", v.to_variant());
    }

    pub fn get_pid(&self) -> u64 {
        self.pid
    }

    pub fn set_pid(&mut self, v: u64) {
        self.pid = v;
        self.emit_chaned("pid", v.to_string().to_gstring().to_variant());
    }
}

use std::sync::atomic::{AtomicBool, Ordering};

use godot::{prelude::*};
use crate::kawtn_print;

#[derive(GodotClass, Debug)]
#[class(singleton)]
pub struct Settings {
    base: Base<Object>,

    #[var(get = get_ip_addr, set = set_ip_addr)]
    ip_addr: GString,

    ip_connected: AtomicBool,
}

#[godot_api]
impl IObject for Settings {
    fn init(base: Base<Object>) -> Self {
        kawtn_print!("player settings load");

        Self {
            base,
            ip_addr: GString::new(),
            ip_connected: AtomicBool::new(false)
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

    #[func]
    pub fn get_ip_addr(&self) -> GString {
        self.ip_addr.clone()
    }

    #[func]
    pub fn set_ip_addr(&mut self, v: GString) {
        if self.ip_addr == v {
            return;
        }

        self.ip_addr = v.clone();
        self.emit_chaned("ip_addr", v.to_variant());
    }

    #[func]
    pub fn get_ip_connected(&self) -> bool {
        self.ip_connected.load(Ordering::Acquire)
    }

    #[func]
    pub fn set_ip_connected(&mut self, v: bool) {
        if self.get_ip_connected() == v {
            return;
        }

        self.ip_connected.store(v, Ordering::Release);
        self.emit_chaned("ip_connected", v.to_variant());
    }
}

use godot::{
    classes::{ConfigFile, DirAccess, ProjectSettings, object::ConnectFlags},
    global::Error,
    prelude::*,
};

use crate::client::settings::Settings;
use crate::kawtn_print;

const SAVE_PATH: &str = "user://settings.cfg";

#[derive(GodotClass, Debug)]
#[class(base=Node)]
pub struct SettingsWatcher {
    base: Base<Node>,

    file: OnReady<Gd<ConfigFile>>,

    #[export]
    #[var(get = get_ip_str, set = set_ip_str)]
    ip_str: GString,

    #[export]
    #[var(get = get_connected, set = set_connected)]
    connected: bool,

    #[export]
    #[var(get = get_puid, set = set_puid)]
    puid: GString,
}

#[godot_api]
impl INode for SettingsWatcher {
    fn init(base: Base<Node>) -> Self {
        Self {
            base,
            file: OnReady::new(|| ConfigFile::new_gd()),
            ip_str: GString::new(),
            connected: false,
            puid: u64::MAX.to_string().to_gstring(),
        }
    }

    fn ready(&mut self) {
        kawtn_print!("hello SettingsWatcher");

        let callback1 = self.base().callable("on_setting_changed");
        Settings::singleton().connect_flags("setting_changed", &callback1, ConnectFlags::DEFERRED);

        self.load_file();

        self.ip_str = Settings::singleton().bind_mut().get_ip_addr();
        self.connected = Settings::singleton().bind_mut().get_ip_connected();
    }
}

#[godot_api]
impl SettingsWatcher {
    #[func]
    fn on_setting_changed(&mut self, key: GString, value: Variant) {
        match key.to_string().as_str() {
            "ip_addr" => {
                kawtn_print!(
                    "{:?} got signal of ip_addr := {:?}",
                    self.base().get_name(),
                    value
                );
                self.ip_str = value.to();
            }

            "ip_connected" => {
                kawtn_print!(
                    "{:?} got signal of ip_connected := {:?}",
                    self.base().get_name(),
                    value
                );
                self.connected = value.to();
            }

            "pid" => {
                kawtn_print!(
                    "{:?} got signal of pid := {:?}",
                    self.base().get_name(),
                    value
                );
                self.puid = value.to();
            }

            _ => return, // function return
        }

        self.base_mut().notify_property_list_changed();
        self.save_file();
    }

    #[func]
    fn get_connected(&self) -> bool {
        self.connected
    }

    #[func]
    fn set_connected(&mut self, v: bool) {
        self.connected = v;
        Settings::singleton().bind_mut().set_ip_connected(v);
    }

    #[func]
    fn get_ip_str(&self) -> GString {
        self.ip_str.clone()
    }

    #[func]
    fn set_ip_str(&mut self, v: GString) {
        self.ip_str = v.clone();
        Settings::singleton().bind_mut().set_ip_addr(v);
    }

    #[func]
    fn get_puid(&self) -> GString {
        self.puid.clone()
    }

    #[func]
    fn set_puid(&mut self, v: GString) {
        match v.to_string().parse::<u64>() {
            Ok(x) => {
                Settings::singleton().bind_mut().set_pid(x);
            }
            Err(_x) => {
                kawtn_print!("invalid puid: {}", v);
            }
        }
        self.puid = v;
    }

    fn load_file(&mut self) {
        if let Error::OK = self.file.load(SAVE_PATH) {
            let a = self.file.get_value("data", "ip_str").to();
            self.set_ip_str(a);

            let b = self.file.get_value("data", "connected").to();
            self.set_connected(b);

            let c = self.file.get_value("data", "puid").to();
            self.set_puid(c);

            kawtn_print!("load config file: {:?}", self.file);
        } else {
            DirAccess::remove_absolute(SAVE_PATH);
            self.save_file();
        }
    }

    fn save_file(&mut self) {
        kawtn_print!(
            "save config file: {:?}",
            ProjectSettings::singleton().globalize_path(SAVE_PATH)
        );

        self.file
            .set_value("data", "ip_str", &self.ip_str.to_variant());
        self.file
            .set_value("data", "connected", &self.connected.to_variant());
        self.file.set_value("data", "puid", &self.puid.to_variant());
        self.file.save(SAVE_PATH);
    }
}

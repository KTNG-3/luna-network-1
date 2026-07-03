use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};

use godot::{
    classes::{Button, TextEdit, object::ConnectFlags},
    obj::Singleton,
    prelude::*,
};

use crate::client::settings::Settings;

#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct Player {
    base: Base<Node3D>,
    text: OnReady<Gd<TextEdit>>,
    button: OnReady<Gd<Button>>,
    server_addr: SocketAddr,
}

#[godot_api]
impl INode3D for Player {
    fn init(base: Base<Node3D>) -> Self {
        Self {
            base,
            text: OnReady::from_node("%TextEdit"),
            button: OnReady::from_node("%Button"),
            server_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 5000),
        }
    }

    fn ready(&mut self) {
        godot_print_rich!("hello Player");

        let callback1 = self.base().callable("on_setting_changed");
        Settings::singleton().connect_flags("setting_changed", &callback1, ConnectFlags::DEFERRED);

        let callback2 = self.base().callable("on_text_set");
        self.text
            .connect_flags("lines_edited_from", &callback2, ConnectFlags::DEFERRED);

        let callback3 = self.base().callable("on_button");
        self.button
            .connect_flags("pressed", &callback3, ConnectFlags::DEFERRED);

        self.text
            .set_text(&Settings::singleton().bind().get_ip_addr());

        if Settings::singleton().bind().get_ip_connected() {
            self.button.set_text("Disconnect");
        } else {
            self.button.set_text("Connect");
        }

        if Settings::singleton().bind().get_ip_connected() {
            self.connect();
        }
    }
}

#[godot_api]
impl Player {
    // please be care full of recursive-call
    // there is no warning

    #[func]
    fn on_setting_changed(&mut self, key: GString, value: Variant) {
        match key.to_string().as_str() {
            "ip_addr" => {
                godot_print_rich!(
                    "{:?} got signal of ip_addr := {:?}",
                    self.base().get_name(),
                    value
                );

                if self.text.get_text() != value.to_string().to_gstring() {
                    self.text
                        .set_text(&Settings::singleton().bind().get_ip_addr());
                }

                let ip_read: String = value.to();
                match ip_read.trim().to_socket_addrs() {
                    Ok(mut addrs_into) => {
                        if let Some(addr) = addrs_into.next() {
                            self.server_addr = addr;
                        } else {
                            godot_error!("Could not resolve address: {}", ip_read.trim());
                        }
                    }
                    Err(e) => {
                        godot_error!("Invalid address '{}': {}", ip_read.trim(), e);
                    }
                }
            }

            "ip_connected" => {
                godot_print_rich!(
                    "{:?} got signal of ip_connected := {:?}",
                    self.base().get_name(),
                    value
                );

                let k: bool = value.to();
                if k {
                    self.button.set_text("Disconnect");
                } else {
                    self.button.set_text("Connect");
                }
            }

            _ => (),
        }
    }

    #[func]
    fn on_text_set(&mut self, _from_line: Variant, _to_line: Variant) {
        Settings::singleton()
            .bind_mut()
            .set_ip_addr(self.text.get_text());
    }

    #[func]
    fn on_button(&mut self) {
        if Settings::singleton().bind().get_ip_connected() {
            self.disconnect();
        } else {
            self.connect();
        }
    }

    fn connect(&mut self) {
        godot_print_rich!("connected!");
        Settings::singleton().bind_mut().set_ip_connected(true);
    }

    fn disconnect(&mut self) {
        godot_print_rich!("disconnect!");
        Settings::singleton().bind_mut().set_ip_connected(false);
    }
}

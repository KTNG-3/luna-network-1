use godot::{classes::Os, prelude::*};

use crate::{kawtn_print, shared::logger::set_logger_name};

#[derive(GodotClass)]
#[class(base=Node)]
struct IntiAutoLoader {
    base: Base<Node>,
    client_scene: Gd<PackedScene>,
    server_scene: Gd<PackedScene>,
}

#[godot_api]
impl INode for IntiAutoLoader {
    fn init(base: Base<Node>) -> Self {
        Self {
            base,
            client_scene: load("res://client.tscn"),
            server_scene: load("res://server.tscn"),
        }
    }

    fn ready(&mut self) {
        godot_print_rich!("hello init_auto_loader");

        let os = Os::singleton();
        let args = os.get_cmdline_user_args();

        for i in 0..args.len() {
            godot_print_rich!("Arg {}: {:?}", i, args.get(i));
        }

        if args.contains("--server") {
            set_logger_name("server");
            kawtn_print!("launch server side");
            if let Some(x) = self.server_scene.instantiate() {
                kawtn_print!("spawn successfull!");
                self.base_mut()
                    .get_tree()
                    .get_root()
                    .call_deferred("add_child", &[x.to_variant()]);
            }
        } else {
            set_logger_name("client");
            kawtn_print!("launch client side");
            if let Some(x) = self.client_scene.instantiate() {
                kawtn_print!("spawn successfull!");
                self.base_mut()
                    .get_tree()
                    .get_root()
                    .call_deferred("add_child", &[x.to_variant()]);
            }
        }
    }
}

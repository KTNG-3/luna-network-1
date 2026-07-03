use godot::prelude::*;

mod client;
mod server;
mod shared;

struct MyExtension;

#[gdextension]
unsafe impl ExtensionLibrary for MyExtension {}

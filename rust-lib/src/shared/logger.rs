use std::sync::{Mutex, OnceLock};

static LOGGER_NAME: OnceLock<Mutex<String>> = OnceLock::new();

fn get_logger_name() -> &'static Mutex<String> {
    LOGGER_NAME.get_or_init(|| Mutex::new(String::new()))
}

pub fn read_logger_name() -> String {
    let mutex_ref = get_logger_name();
    let data = mutex_ref.lock().unwrap();
    data.clone()
}

pub fn set_logger_name(name: &str) {
    let mutex_ref = get_logger_name();
    let mut data = mutex_ref.lock().unwrap();
    data.push_str(name);
}

#[macro_export]
macro_rules! kawtn_print {
    ($fmt:literal $(, $args:expr_2021)* $(,)?) => {
        let a = format!($fmt $(, $args)*);
        godot::prelude::godot_print_rich!("[{}] {}", crate::shared::logger::read_logger_name(), a);
    };
}

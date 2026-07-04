use std::{
    collections::HashMap,
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, SystemTime},
};

use godot::{
    classes::{Button, ISprite2D, Input, TextEdit, object::ConnectFlags},
    obj::Singleton,
    prelude::*,
};

use message_io::network::{NetEvent, Transport};
use message_io::node::{self, NodeEvent};
use postcard::{from_bytes, to_allocvec};
use renet::{Bytes, ConnectionConfig, RenetClient};
use renet_netcode::{ClientAuthentication, NetcodeClientTransport};

use crate::{
    client::entity::Entity,
    kawtn_print,
    shared::consts::{
        DISCONNECT_SEND_CHANNEL, GameChannel, GameContent, PLAYER_SPEED, POS_SEND_CHANNEL,
        POS_UPDATE_CHANNEL, PROTOCOL_VERSION,
    },
};

enum Signal {
    ConnectTimeout,
}

use crate::{client::settings::Settings, shared::consts::PreContent};

#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct Player {
    base: Base<Node3D>,
    text: OnReady<Gd<TextEdit>>,
    button: OnReady<Gd<Button>>,
    server_addr: SocketAddr,
    client_x: Option<RenetClient>,
    transport_x: Option<NetcodeClientTransport>,
    data_pos: HashMap<u64, Gd<Entity>>,
    now: SystemTime,
    client_id: u64,
    clear_up: bool,
    base_seed: u64,
}

#[godot_api]
impl INode3D for Player {
    fn init(base: Base<Node3D>) -> Self {
        Self {
            base,
            text: OnReady::from_node("%TextEdit"),
            button: OnReady::from_node("%Button"),
            server_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 5000),
            client_x: None,
            transport_x: None,
            data_pos: HashMap::new(),
            now: SystemTime::now(),
            client_id: u64::MAX,
            clear_up: false,
            base_seed: 1
        }
    }

    fn ready(&mut self) {
        kawtn_print!("hello Player");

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

            self.client_id = Settings::singleton().bind().get_pid();

            if !self.connect() {
                self.disconnect();
            }
        } else {
            self.button.set_text("Connect");
        }
    }

    fn physics_process(&mut self, _delta: f64) {
        let Some(mut client) = self.client_x.take() else {
            return;
        };
        let Some(mut transport) = self.transport_x.take() else {
            self.client_x = Some(client);
            return;
        };

        let mut v = Vector2::ZERO;
        let i = Input::singleton();
        if i.is_action_pressed("w") {
            v.y -= 1.0;
        }
        if i.is_action_pressed("a") {
            v.x -= 1.0;
        }
        if i.is_action_pressed("s") {
            v.y += 1.0;
        }
        if i.is_action_pressed("d") {
            v.x += 1.0;
        }
        v *= PLAYER_SPEED;
        v.normalized_or_zero();

        let next = SystemTime::now();
        let duration = next.duration_since(self.now).unwrap();
        self.now = next;

        client.update(duration);
        if let Err(x) = transport.update(duration, &mut client) {
            kawtn_print!("transport error {:?}", x);
            client.disconnect();
            self.disconnect();
            self.clean();
            return;
        } else if self.clear_up {
            client.send_message(GameChannel::DisconnectSend as u8, Bytes::new());
        } else if client.is_connected() {
            if !v.is_zero_approx() {
                if let Some(x) = self.data_pos.get_mut(&self.client_id) {
                    let mut pos = x.get_position();
                    pos += v;
                    if pos.x < 0.0 {
                        pos.x = 0.0;
                    }
                    if pos.x > 800.0 {
                        pos.x = 800.0;
                    }
                    if pos.y < 0.0 {
                        pos.y = 0.0;
                    }
                    if pos.y > 550.0 {
                        pos.y = 550.0;
                    }

                    x.set_position(pos);

                    let data = GameContent {
                        pid: self.client_id,
                        pos,
                    };

                    client.send_message(GameChannel::PositionSend as u8, data.to_renet_bytes());
                }
            }

            while let Some(compact) = client.receive_message(GameChannel::PositionUpdate as u8) {
                let data = GameContent::from_renet_bytes(&compact);
                kawtn_print!("get message from {}", data.pid);

                // --
                // PLAYER UPDATE
                // --

                if !self.data_pos.contains_key(&data.pid) {
                    let mut node: Gd<Entity> = Gd::from_init_fn(|base| Entity::init(base));
                    self.base_mut().call_deferred("add_child", &[node.to_variant()]);
                    node.bind_mut().load(self.base_seed + data.pid);
                    self.data_pos.insert(data.pid, node);
                }

                if let Some(x) = self.data_pos.get_mut(&data.pid) {
                    x.set_position(data.pos);
                }
            }
        }

        if let Err(_x) = transport.send_packets(&mut client) {
            client.disconnect();
            self.base_mut().call_deferred("clean", &[]);
        }

        self.client_x = Some(client);
        self.transport_x = Some(transport);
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
                kawtn_print!(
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
                            kawtn_print!("Could not resolve address: {}", ip_read.trim());
                        }
                    }
                    Err(e) => {
                        kawtn_print!("Invalid address '{}': {}", ip_read.trim(), e);
                    }
                }
            }

            "ip_connected" => {
                kawtn_print!(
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

    #[func]
    fn connect(&mut self) -> bool {
        let server_addr_str = Settings::singleton().bind().get_ip_addr().to_string();
        let server_addr = match server_addr_str.trim().to_socket_addrs() {
            Ok(mut addrs_into) => {
                if let Some(addr) = addrs_into.next() {
                    addr
                } else {
                    kawtn_print!("Could not resolve address: {}", server_addr_str.trim());
                    return false;
                }
            }
            Err(e) => {
                kawtn_print!("Invalid address '{}': {}", server_addr_str.trim(), e);
                return false;
            }
        };

        kawtn_print!("try to connect to {:?}", server_addr);

        let (handler, listener) = node::split::<Signal>();

        let (_server, _local_addr) =
            match handler.network().connect(Transport::FramedTcp, server_addr) {
                io::Result::Ok(x) => x,
                io::Result::Err(x) => {
                    kawtn_print!("can not connect to server: {:?}", x);
                    return false;
                }
            };

        let is_connected = AtomicBool::new(false);
        handler
            .signals()
            .send_with_timer(Signal::ConnectTimeout, Duration::from_secs(10));

        let (tx, rx) = mpsc::channel::<PreContent>();

        let client_id_clone = self.client_id.clone();
        listener.for_each(move |event| match event {
            NodeEvent::Network(net_event) => match net_event {
                NetEvent::Connected(endpoint, ok) => {
                    if ok {
                        is_connected.store(true, Ordering::Release);
                        kawtn_print!("client connected!");

                        let trust_pid_package = to_allocvec(&client_id_clone).unwrap();
                        handler.network().send(endpoint, &trust_pid_package);
                    } else {
                        kawtn_print!("can not connect to server");
                        handler.stop();
                    }
                }
                NetEvent::Accepted(_, _) => unreachable!(), // Only generated by listening
                NetEvent::Message(_endpoint, compact) => {
                    let data: PreContent = from_bytes(&compact).unwrap();
                    tx.send(data).unwrap();
                    handler.stop();
                }
                NetEvent::Disconnected(_endpoint) => {
                    kawtn_print!("client disconnect!");
                    handler.stop();
                }
            },
            NodeEvent::Signal(sig_event) => match sig_event {
                Signal::ConnectTimeout => {
                    if !is_connected.load(Ordering::Acquire) {
                        kawtn_print!("time out (unreachable?)");
                        handler.stop();
                    }
                }
            },
        });

        let resolved_data = match rx.try_recv() {
            Ok(x) => x,
            Err(_x) => {
                return false;
            }
        };

        kawtn_print!("received {:?}", resolved_data);
        self.base_seed = resolved_data.base_seed;

        // --
        // --
        // RENET
        // --
        // --

        let connection: ConnectionConfig = ConnectionConfig {
            client_channels_config: vec![POS_SEND_CHANNEL, DISCONNECT_SEND_CHANNEL],
            server_channels_config: vec![POS_UPDATE_CHANNEL],
            ..Default::default()
        };
        self.client_x = Some(RenetClient::new(connection));

        let client_id = resolved_data.pid;
        self.client_id = client_id;
        kawtn_print!("assign client_id: {}", client_id);

        let server_addr = match resolved_data.join_addr.trim().to_socket_addrs() {
            Ok(mut addrs_into) => {
                if let Some(addr) = addrs_into.next() {
                    addr
                } else {
                    kawtn_print!(
                        "Could not resolve address: {}",
                        resolved_data.join_addr.trim()
                    );
                    return false;
                }
            }
            Err(e) => {
                kawtn_print!(
                    "Invalid address '{}': {}",
                    resolved_data.join_addr.trim(),
                    e
                );
                return false;
            }
        };

        let bind_addr: SocketAddr = match server_addr {
            SocketAddr::V4(_) => SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0),
            SocketAddr::V6(_) => SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), 0),
        };
        let socket: UdpSocket = UdpSocket::bind(bind_addr).unwrap();
        self.now = SystemTime::now();
        let current_time = self.now.duration_since(SystemTime::UNIX_EPOCH).unwrap();
        let authentication = ClientAuthentication::Unsecure {
            protocol_id: PROTOCOL_VERSION,
            client_id,
            server_addr,
            user_data: None,
        };

        let t = match NetcodeClientTransport::new(current_time, authentication, socket) {
            Ok(x) => x,
            Err(x) => {
                kawtn_print!("new transport error {:?}", x);
                return false;
            }
        };
        self.transport_x = Some(t);

        kawtn_print!("renet binding at {:?}", bind_addr);
        kawtn_print!("renet listening at {:?}", server_addr);

        Settings::singleton().bind_mut().set_pid(client_id);
        Settings::singleton().bind_mut().set_ip_connected(true);
        return true;
    }

    #[func]
    fn clean(&mut self) {
        if !self.clear_up {
            return;
        };

        kawtn_print!("disconnect!");
        self.client_x.take();
        self.transport_x.take();
        for x in self.data_pos.values_mut().into_iter() {
            x.queue_free();
        }
        self.data_pos.clear();
        self.clear_up = false;
        Settings::singleton().bind_mut().set_ip_connected(false);
    }

    #[func]
    fn disconnect(&mut self) {
        if let Some(client) = self.client_x.take() {
            self.clear_up = true;
            self.client_x = Some(client);
        }

        Settings::singleton().bind_mut().set_ip_connected(false);
    }
}

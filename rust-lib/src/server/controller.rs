use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use godot::classes::object::ConnectFlags;
use godot::classes::{Button, ISprite2D};
use godot::{classes::TextEdit, prelude::*};

use message_io::network::{NetEvent, Transport};
use message_io::node::{self};
use postcard::{from_bytes, to_allocvec};
use renet::{ConnectionConfig, RenetServer, ServerEvent};
use renet_netcode::{NetcodeServerTransport, ServerConfig};

use crate::client::entity::Entity;
use crate::kawtn_print;
use crate::shared::consts::*;

static PLAYER_COUNTER: AtomicU64 = AtomicU64::new(0);
static GAME_ADDR: OnceLock<Mutex<String>> = OnceLock::new();

#[derive(GodotClass)]
#[class(base=Node2D)]
struct Controller {
    base: Base<Node2D>,
    text_local: OnReady<Gd<TextEdit>>,
    text_public: OnReady<Gd<TextEdit>>,
    button: OnReady<Gd<Button>>,
    server_x: Option<RenetServer>,
    transport_x: Option<NetcodeServerTransport>,
    data_pos: HashMap<u64, Gd<Entity>>,
    now: SystemTime,
    base_seed: u64,
}

#[godot_api]
impl INode2D for Controller {
    fn init(base: Base<Node2D>) -> Self {
        Self {
            base,
            text_local: OnReady::from_node("%TextEditPort"),
            text_public: OnReady::from_node("%TextEditPublic"),
            button: OnReady::from_node("%ButtonServer"),
            server_x: None,
            transport_x: None,
            data_pos: HashMap::new(),
            now: SystemTime::now(),
            base_seed: rand::random_range(0..=1_000_000),
        }
    }

    fn ready(&mut self) {
        kawtn_print!("hello Controller");

        let callback1 = self.base().callable("start_button");
        self.button
            .connect_flags("pressed", &callback1, ConnectFlags::DEFERRED);
    }

    // run at fix rate
    fn physics_process(&mut self, _delta: f64) {
        let Some(mut server) = self.server_x.take() else {
            return;
        }; // take the ownership
        let Some(mut transport) = self.transport_x.take() else {
            self.server_x = Some(server);
            return;
        };

        let next = SystemTime::now();
        let duration = next.duration_since(self.now).unwrap();
        self.now = next;

        server.update(duration);
        transport.update(duration, &mut server).unwrap();

        while let Some(event) = server.get_event() {
            // queue data structure
            match event {
                ServerEvent::ClientConnected { client_id } => {
                    kawtn_print!("renet client {} connected", client_id);

                    let mut self_data = GameContent {
                        pid: client_id,
                        pos: Vector2::ZERO,
                    };

                    if let Some(x) = self.data_pos.get(&client_id) {
                        kawtn_print!("renet rejoin {}", client_id);
                        self_data.pos = x.get_position();
                    } else {
                        let mut node: Gd<Entity> = Gd::from_init_fn(|base| Entity::init(base));
                        self.base_mut()
                            .call_deferred("add_child", &[node.to_variant()]);
                        node.bind_mut().load(self.base_seed + client_id);
                        self.data_pos.insert(client_id, node);
                    }

                    server.broadcast_message(
                        GameChannel::PositionUpdate as u8,
                        self_data.to_renet_bytes(),
                    );

                    for (other_id, other_entity) in self.data_pos.iter_mut()
                    {
                        let other_data = GameContent {
                            pid: *other_id,
                            pos: other_entity.get_position(),
                        };
                        server.send_message(
                            client_id,
                            GameChannel::PositionUpdate as u8,
                            other_data.to_renet_bytes(),
                        );
                    }
                }
                ServerEvent::ClientDisconnected { client_id, reason } => {
                    kawtn_print!("renet client {client_id} disconnected by {reason}");
                }
            }
        }

        for client_id in server.clients_id() {
            while let Some(message) =
                server.receive_message(client_id, GameChannel::PositionSend as u8)
            {
                let data = GameContent::from_renet_bytes(&message);
                if let Some(x) = self.data_pos.get_mut(&data.pid) {
                    x.set_position(data.pos);
                    x.notify_property_list_changed();
                }

                server.broadcast_message_except(
                    client_id,
                    GameChannel::PositionUpdate as u8,
                    message,
                );
            }

            while let Some(_message) =
                server.receive_message(client_id, GameChannel::DisconnectSend as u8)
            {
                server.disconnect(client_id);
            }
        }

        transport.send_packets(&mut server);

        self.server_x = Some(server); // send back the ownership
        self.transport_x = Some(transport);
    }
}

#[godot_api]
impl Controller {
    #[func]
    fn start_button(&mut self) {
        self.button.set_disabled(true);

        let mut pub_addr: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), PORT);
        if let Ok(mut addrs_into) = self
            .text_public
            .get_text()
            .to_string()
            .trim()
            .to_socket_addrs()
        {
            if let Some(addr) = addrs_into.next() {
                pub_addr = addr;
                kawtn_print!("set public_addresses");
            } else {
                self.text_public.set_text(&pub_addr.to_string());
            }
        } else {
            self.text_public.set_text(&pub_addr.to_string());
        }

        self.start_game(pub_addr);
        self.start_menu(pub_addr);
    }

    fn get_game_addr() -> &'static Mutex<String> {
        GAME_ADDR.get_or_init(|| Mutex::new(String::new()))
    }

    fn start_game(&mut self, pub_addr: SocketAddr) {
        let mutex_ref = Controller::get_game_addr();
        let mut data = mutex_ref.lock().unwrap();
        data.push_str(&pub_addr.to_string());

        let connection = ConnectionConfig {
            client_channels_config: vec![POS_SEND_CHANNEL, DISCONNECT_SEND_CHANNEL],
            server_channels_config: vec![POS_UPDATE_CHANNEL],
            ..Default::default()
        };
        self.server_x = Some(RenetServer::new(connection));

        let bind_addr: SocketAddr = match pub_addr {
            SocketAddr::V4(_) => SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), PORT),
            SocketAddr::V6(_) => SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), PORT),
        };
        let socket = UdpSocket::bind(bind_addr).unwrap();
        self.now = SystemTime::now();
        let server_config = ServerConfig {
            current_time: self.now.duration_since(SystemTime::UNIX_EPOCH).unwrap(),
            max_clients: 10,
            protocol_id: PROTOCOL_VERSION,
            public_addresses: vec![pub_addr],
            authentication: renet_netcode::ServerAuthentication::Unsecure,
        };
        self.transport_x = Some(NetcodeServerTransport::new(server_config, socket).unwrap());

        kawtn_print!("game listening to UDP at: {:?}", pub_addr);
        kawtn_print!("game bind to UDP at: {:?}", bind_addr);
    }

    fn start_menu(&mut self, pub_addr: SocketAddr) {
        let bind_addr: SocketAddr = match pub_addr {
            SocketAddr::V4(_) => SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), PORT),
            SocketAddr::V6(_) => SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), PORT),
        };

        let (handler, listener) = node::split::<()>();
        handler
            .network()
            .listen(Transport::FramedTcp, bind_addr)
            .unwrap();

        self.text_local
            .set_text(&format!("{:?}", bind_addr).to_gstring());

        kawtn_print!("menu bind to TCP port: {}", bind_addr);

        let mut knowned: HashSet<u64> = HashSet::new();
        let seed_clone: u64 = self.base_seed.clone();
        std::thread::spawn(move || {
            // Read incoming network events.
            listener.for_each(move |event| match event.network() {
                NetEvent::Connected(_, _) => unreachable!(), // Used for explicit connections. (happen on client side)
                NetEvent::Accepted(endpoint, _listener) => {
                    kawtn_print!("Client connected {:?}", endpoint.addr());
                } // Tcp or Ws
                NetEvent::Message(endpoint, data) => {
                    let mut pid: u64 = from_bytes(&data).unwrap();
                    if !knowned.contains(&pid) {
                        // write priority
                        PLAYER_COUNTER.fetch_add(1, Ordering::Release);
                        pid = PLAYER_COUNTER.load(Ordering::Acquire);
                        knowned.insert(pid);
                        kawtn_print!("assign new pid {:?}", pid);
                    } else {
                        kawtn_print!("rejoin with pid {:?}", pid);
                    }

                    let mutex_ref = Controller::get_game_addr();
                    let join_addr_data = mutex_ref.lock().unwrap();

                    let data = PreContent {
                        pid,
                        join_addr: join_addr_data.clone(),
                        base_seed: seed_clone,
                    };
                    let compact = to_allocvec(&data).unwrap();

                    let status = handler.network().send(endpoint, &compact);

                    kawtn_print!("sending data <{:?}> {:?}", status, data);
                }
                NetEvent::Disconnected(endpoint) => {
                    kawtn_print!("Client disconnected {:?}", endpoint.addr());
                } //Tcp or Ws
            });
        });
    }
}

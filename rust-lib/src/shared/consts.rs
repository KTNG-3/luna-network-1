use std::time::Duration;

use godot::prelude::*;
use postcard::{from_bytes, to_allocvec};
use renet::{Bytes, ChannelConfig, SendType};
use serde::{Deserialize, Serialize};

// UDP_server and TCP_server can live in a same port
// (but not 2 TCP_server)

// if there need to be a seperate port
// please use port range (ex. 7000-7100)

pub const PORT: u16 = 7201;

#[derive(Serialize, Deserialize)]
pub struct GameContent {
    pub pid: u64,
    pub pos: Vector2,
}

impl GameContent {
    pub fn to_renet_bytes(&self) -> Bytes {
        to_allocvec(&self).unwrap().into()
    }

    pub fn from_renet_bytes(b: &Bytes) -> Self {
        from_bytes(&b).unwrap()
    }
}

pub enum GameChannel {
    PositionSend = 0,
    PositionUpdate = 1,
    DisconnectSend = 2,
}

// client -> server
pub const POS_SEND_CHANNEL: ChannelConfig = ChannelConfig {
    channel_id: GameChannel::PositionSend as u8,
    max_memory_usage_bytes: 10 * 1024 * 1024,
    send_type: SendType::Unreliable,
};

// server -> client
pub const POS_UPDATE_CHANNEL: ChannelConfig = ChannelConfig {
    channel_id: GameChannel::PositionUpdate as u8,
    max_memory_usage_bytes: 10 * 1024 * 1024,
    send_type: SendType::Unreliable,
};

pub const DISCONNECT_SEND_CHANNEL: ChannelConfig = ChannelConfig {
    channel_id: GameChannel::DisconnectSend as u8,
    max_memory_usage_bytes: 5 * 1024 * 1024,
    send_type: SendType::ReliableOrdered {
        resend_time: Duration::from_secs(1),
    },
};

pub const PROTOCOL_VERSION: u64 = 0;

#[derive(Serialize, Deserialize, Debug)]
pub struct PreContent {
    pub pid: u64,
    pub join_addr: String,
    pub base_seed: u64,
}

pub const PLAYER_SPEED: f32 = 5.0;

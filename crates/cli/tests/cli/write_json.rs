use crate::write_reply::write_reply;
use serde_json::Value;
use std::net::TcpStream;

pub fn write_json(stream: &mut TcpStream, body: &Value) {
    write_reply(stream, 200, "", body);
}

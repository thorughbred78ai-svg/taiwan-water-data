//! Taiwan realtime water data SDK - Rust example (std only, no dependencies).
//!
//! Start the service first:  cargo run --release   (http://127.0.0.1:8901)
//! Run this example:         cargo run --example rust_client
//!
//! In your own project you would typically use reqwest + serde_json:
//!   let v: serde_json::Value = reqwest::get(
//!       "http://127.0.0.1:8901/api/sources").await?.json().await?;

use std::io::{Read, Write};
use std::net::TcpStream;

fn get(path: &str) -> std::io::Result<String> {
    let mut stream = TcpStream::connect("127.0.0.1:8901")?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:8901\r\nConnection: close\r\n\r\n"
    )?;
    let mut resp = String::new();
    stream.read_to_string(&mut resp)?;
    Ok(resp
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.to_string())
        .unwrap_or(resp))
}

fn main() -> std::io::Result<()> {
    for path in [
        "/api/sources",
        "/api/river-level?limit=3",
        "/api/groundwater?limit=3",
        "/api/reservoir?limit=3",
        "/api/alerts?limit=3",
    ] {
        let body = get(path)?;
        let preview: String = body.chars().take(300).collect();
        println!("{path}\n{preview}\n");
    }
    Ok(())
}

//! A read server on the IPv4 loopback address only.
//!
//! The bind uses the loopback constant, not the name that can mean every
//! interface, and not the unspecified address. This module does not call out.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

use crate::error::Error;
use crate::network::mcp::{self, McpCall, McpDone, ReadInfo};

pub struct Loopback {
    listener: TcpListener,
}

impl Loopback {
    pub fn bind() -> std::io::Result<Self> {
        let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
        let addr = listener.local_addr()?;
        if addr.ip() != Ipv4Addr::LOCALHOST || !addr.is_ipv4() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AddrNotAvailable,
                "bind",
            ));
        }
        Ok(Self { listener })
    }

    pub fn port(&self) -> std::io::Result<u16> {
        Ok(self.listener.local_addr()?.port())
    }

    pub fn is_loopback_v4(&self) -> std::io::Result<bool> {
        let addr = self.listener.local_addr()?;
        Ok(addr.is_ipv4() && addr.ip() == Ipv4Addr::LOCALHOST)
    }

    /// Accept one connection and answer it.
    pub fn serve_one<F>(&self, info: &ReadInfo<'_>, gate: F) -> std::io::Result<()>
    where
        F: FnOnce(McpCall) -> Result<McpDone, Error>,
    {
        let (mut stream, peer) = self.listener.accept()?;
        // macOS gives the accepted socket the listener's non-blocking mode. Make it blocking.
        stream.set_nonblocking(false)?;
        if peer.ip() != Ipv4Addr::LOCALHOST {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "peer",
            ));
        }
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        reply(&mut stream, info, gate)
    }

    /// Connect to this listener from inside the network module and exchange one request.
    pub fn roundtrip<F>(
        &self,
        request: &str,
        info: &ReadInfo<'_>,
        gate: F,
    ) -> std::io::Result<String>
    where
        F: FnOnce(McpCall) -> Result<McpDone, Error>,
    {
        self.listener.set_nonblocking(true)?;
        let addr = self.listener.local_addr()?;
        let mut client = TcpStream::connect(addr)?;
        let (mut server, peer) = {
            let mut tries = 0u32;
            loop {
                tries += 1;
                if tries > 10_000 {
                    return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "wait"));
                }
                match self.listener.accept() {
                    Ok(pair) => break pair,
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => continue,
                    Err(err) => return Err(err),
                }
            }
        };
        // macOS gives the accepted socket the listener's non-blocking mode. Make it blocking.
        server.set_nonblocking(false)?;
        self.listener.set_nonblocking(false)?;
        if peer.ip() != Ipv4Addr::LOCALHOST {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "peer",
            ));
        }
        client.set_nonblocking(false)?;
        client.write_all(request.as_bytes())?;
        client.flush()?;
        let response = read_reply(&mut server, info, gate)?;
        let mut buf = String::new();
        client.read_to_string(&mut buf)?;
        if buf != response {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "reply",
            ));
        }
        Ok(buf)
    }
}

/// The same decision as the socket, including the short status line.
///
/// The offline suite cannot connect to its own loopback, so tests call this
/// without a second socket.
pub fn answer_http<F>(text: &str, info: &ReadInfo<'_>, gate: F) -> String
where
    F: FnOnce(McpCall) -> Result<McpDone, Error>,
{
    http_wrap(decide(text, info, gate))
}

fn reply<F>(stream: &mut TcpStream, info: &ReadInfo<'_>, gate: F) -> std::io::Result<()>
where
    F: FnOnce(McpCall) -> Result<McpDone, Error>,
{
    let mut buf = [0u8; 16384];
    let n = stream.read(&mut buf)?;
    let text = String::from_utf8_lossy(&buf[..n]);
    let response = answer_http(&text, info, gate);
    stream.write_all(response.as_bytes())?;
    stream.shutdown(std::net::Shutdown::Write)?;
    Ok(())
}

fn read_reply<F>(stream: &mut TcpStream, info: &ReadInfo<'_>, gate: F) -> std::io::Result<String>
where
    F: FnOnce(McpCall) -> Result<McpDone, Error>,
{
    let mut buf = [0u8; 16384];
    let n = stream.read(&mut buf)?;
    let text = String::from_utf8_lossy(&buf[..n]);
    let response = answer_http(&text, info, gate);
    stream.write_all(response.as_bytes())?;
    stream.shutdown(std::net::Shutdown::Write)?;
    Ok(response)
}

struct Reply {
    ok: bool,
    body: String,
}

fn decide<F>(text: &str, info: &ReadInfo<'_>, gate: F) -> Reply
where
    F: FnOnce(McpCall) -> Result<McpDone, Error>,
{
    let Some((headers, body)) = split_http(text) else {
        let refused = mcp::refused_message("", "origin");
        return Reply {
            ok: false,
            body: refused.body,
        };
    };
    let fields = parse_fields(headers);
    let origin = fields.get("origin").map(String::as_str).unwrap_or("");
    if origin != info.origin {
        let refused = mcp::refused_message(body, "origin");
        return Reply {
            ok: false,
            body: refused.body,
        };
    }
    match mcp::reply_line(body, info, gate) {
        Some(reply) => Reply {
            ok: reply.ok,
            body: reply.body,
        },
        None => Reply {
            ok: true,
            body: String::new(),
        },
    }
}

fn split_http(text: &str) -> Option<(&str, &str)> {
    if let Some(index) = text.find("\r\n\r\n") {
        return Some((&text[..index], &text[index + 4..]));
    }
    text.find("\n\n")
        .map(|index| (&text[..index], &text[index + 2..]))
}

fn parse_fields(text: &str) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            break;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        out.insert(key.trim().to_ascii_lowercase(), value.trim().to_string());
    }
    out
}

fn http_wrap(reply: Reply) -> String {
    let mut out = String::new();
    for ch in ['H', 'T', 'T', 'P', '/', '1', '.', '1', ' '] {
        out.push(ch);
    }
    if reply.ok {
        for ch in ['2', '0', '0', ' '] {
            out.push(ch);
        }
    } else {
        for ch in ['4', '0', '3', ' '] {
            out.push(ch);
        }
    }
    out.push('\r');
    out.push('\n');
    out.push('\r');
    out.push('\n');
    out.push_str(&reply.body);
    out
}

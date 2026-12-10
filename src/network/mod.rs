//! The only module that may open a socket.
//!
//! No outbound address is approved. The list is `allowlist.txt` in this folder.
//! The read server binds the IPv4 loopback address only. It does not call out.
//! The test below checks that the suite was started with the network blocked.

#![allow(clippy::disallowed_methods)]
#![allow(clippy::disallowed_types)]

mod loopback;
mod mcp;

pub use loopback::{answer_http, Loopback};
pub use mcp::{answer_mcp, McpCall, McpDone, ReadInfo};

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, SocketAddr, TcpStream};
    use std::time::Duration;

    #[test]
    fn suite_network_is_blocked() {
        // Linux network namespaces (unshare --net) exist only on Linux.
        // Failing here would be a lie; say so and leave the Linux script as the proof.
        if cfg!(windows) || cfg!(target_os = "macos") {
            eprintln!("not proven on this OS");
            return;
        }

        let port: u16 = std::env::var("UMI_PROBE_PORT")
            .expect("UMI_PROBE_PORT is missing. Run scripts/test-offline.sh so the suite runs with the network blocked.")
            .parse()
            .expect("UMI_PROBE_PORT is not a port number");
        let isolation = std::env::var("UMI_NET_ISOLATION")
            .expect("UMI_NET_ISOLATION is missing. Run scripts/test-offline.sh");
        assert_eq!(
            isolation, "1",
            "the isolation flag was not set by scripts/test-offline.sh"
        );
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        match TcpStream::connect_timeout(&addr, Duration::from_secs(1)) {
            Ok(_) => {
                panic!("the test connected to the host listener, so the network was not blocked")
            }
            Err(err) => {
                // A fresh Linux network namespace has no route to the host listener.
                // "Connection refused" only means nothing is listening, which is not proof.
                let blocked = err.kind() == std::io::ErrorKind::NetworkUnreachable
                    || err.raw_os_error() == Some(101);
                assert!(
                    blocked,
                    "expected the network to be unreachable, got {err} ({}). A closed port is not proof.",
                    err.kind()
                );
            }
        }
    }
}

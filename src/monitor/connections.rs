use std::{
    fs,
    net::{Ipv4Addr, Ipv6Addr},
};

#[derive(Clone, Debug)]
pub struct NetworkConnection {
    pub protocol: &'static str,
    pub local_ip: String,
    pub local_port: u16,
    pub remote_ip: String,
    pub remote_port: u16,
    pub state: String,
}

impl NetworkConnection {
    pub fn local_endpoint(&self) -> String {
        format_endpoint(&self.local_ip, self.local_port)
    }

    pub fn remote_endpoint(&self) -> String {
        format_endpoint(&self.remote_ip, self.remote_port)
    }
}

pub fn read_connections() -> Result<Vec<NetworkConnection>, String> {
    let tables = [
        ("/proc/net/tcp", "TCP", false),
        ("/proc/net/tcp6", "TCP", true),
        ("/proc/net/udp", "UDP", false),
        ("/proc/net/udp6", "UDP", true),
    ];
    let mut connections = Vec::new();
    for (path, protocol, ipv6) in tables {
        let contents = match fs::read_to_string(path) {
            Ok(contents) => contents,
            Err(error) if ipv6 && error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("Could not read {path}: {error}")),
        };
        connections.extend(parse_socket_table(&contents, protocol, ipv6));
    }
    Ok(connections)
}

fn parse_socket_table(
    contents: &str,
    protocol: &'static str,
    ipv6: bool,
) -> Vec<NetworkConnection> {
    contents
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            let local = parse_endpoint(fields.get(1)?, ipv6)?;
            let remote = parse_endpoint(fields.get(2)?, ipv6)?;
            let raw_state = fields.get(3)?;
            Some(NetworkConnection {
                protocol,
                local_ip: local.0,
                local_port: local.1,
                remote_ip: remote.0,
                remote_port: remote.1,
                state: connection_state(protocol, raw_state),
            })
        })
        .collect()
}

fn parse_endpoint(value: &str, ipv6: bool) -> Option<(String, u16)> {
    let (address, port) = value.split_once(':')?;
    let port = u16::from_str_radix(port, 16).ok()?;
    let address = if ipv6 {
        if address.len() != 32 || !address.is_ascii() {
            return None;
        }
        let mut bytes = [0; 16];
        for index in 0..4 {
            let word = &address[index * 8..index * 8 + 8];
            let word = u32::from_str_radix(word, 16).ok()?;
            bytes[index * 4..index * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        Ipv6Addr::from(bytes).to_string()
    } else {
        if address.len() != 8 {
            return None;
        }
        let address = u32::from_str_radix(address, 16).ok()?;
        Ipv4Addr::from(address.to_le_bytes()).to_string()
    };
    Some((address, port))
}

fn connection_state(protocol: &str, raw_state: &str) -> String {
    if protocol == "UDP" {
        return match raw_state {
            "01" => "CONNECTED".to_owned(),
            "07" => "UNCONN".to_owned(),
            _ => format!("0x{raw_state}"),
        };
    }
    match raw_state {
        "01" => "ESTABLISHED",
        "02" => "SYN_SENT",
        "03" => "SYN_RECV",
        "04" => "FIN_WAIT1",
        "05" => "FIN_WAIT2",
        "06" => "TIME_WAIT",
        "07" => "CLOSE",
        "08" => "CLOSE_WAIT",
        "09" => "LAST_ACK",
        "0A" => "LISTEN",
        "0B" => "CLOSING",
        "0C" => "NEW_SYN_RECV",
        _ => return format!("0x{raw_state}"),
    }
    .to_owned()
}

fn format_endpoint(address: &str, port: u16) -> String {
    if address.contains(':') {
        format!("[{address}]:{port}")
    } else {
        format!("{address}:{port}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ipv4_tcp_connection_fixture() {
        let fixture = " sl local_address rem_address   st\n 0: 0100007F:1F90 08080808:01BB 01 00000000:00000000 00:00000000 00000000 1000 0 42";
        let connections = parse_socket_table(fixture, "TCP", false);
        assert_eq!(connections.len(), 1);
        assert_eq!(connections[0].local_endpoint(), "127.0.0.1:8080");
        assert_eq!(connections[0].remote_endpoint(), "8.8.8.8:443");
        assert_eq!(connections[0].state, "ESTABLISHED");
    }

    #[test]
    fn parses_ipv6_udp_endpoint_and_formats_brackets() {
        let fixture = " sl local_address rem_address   st\n 0: 00000000000000000000000001000000:0035 00000000000000000000000000000000:0000 07 00000000:00000000 00:00000000 00000000 1000 0 42";
        let connections = parse_socket_table(fixture, "UDP", true);
        assert_eq!(connections.len(), 1);
        assert_eq!(connections[0].local_endpoint(), "[::1]:53");
        assert_eq!(connections[0].remote_endpoint(), "[::]:0");
        assert_eq!(connections[0].state, "UNCONN");
    }

    #[test]
    fn malformed_socket_rows_are_ignored() {
        assert!(parse_socket_table("header\nnot a socket row", "TCP", false).is_empty());
        assert!(parse_endpoint("invalid", false).is_none());
    }
}

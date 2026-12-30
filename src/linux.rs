use crate::Port;
use std::io;
use std::process::Command;

pub fn get_open_ports() -> io::Result<Vec<Port>> {
    let output = Command::new("ss").arg("-Htulnp").output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(parse_port_line)
        .collect())
}

fn extract_process_info(process_str: &str) -> (u32, String) {
    if process_str.is_empty() {
        return (0, String::from("unknown"));
    }

    let name = if let Some(start) = process_str.find("((\"") {
        let after = &process_str[start + 3..];
        if let Some(end) = after.find('"') {
            after[..end].to_string()
        } else {
            String::from("unknown")
        }
    } else {
        String::from("unknown")
    };

    let pid = if let Some(start) = process_str.find("pid=") {
        let after = &process_str[start + 4..];
        let end = after
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(after.len());
        after[..end].parse().unwrap_or(0)
    } else {
        0
    };

    (pid, name)
}

fn parse_port_line(line: &str) -> Option<Port> {
    let parts: Vec<&str> = line.split_whitespace().collect();

    if parts.len() < 6 {
        return None;
    }

    // Format Netid State ... Local Address: Port ...
    let addr_port = parts[4];
    let port_str = addr_port.rsplit(':').next()?;
    let port_number: u16 = port_str.parse().ok()?;
    let process_str = line.split_once("users:").map_or("", |(_, users)| users);
    let (pid, process_name) = extract_process_info(process_str);

    Some(Port {
        port_number,
        protocol: parts[0].to_string(),
        state: parts[1].to_string(),
        pid,
        process_name,
    })
}

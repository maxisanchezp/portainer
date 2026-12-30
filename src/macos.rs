use crate::Port;
use std::io;
use std::process::Command;

pub fn get_open_ports() -> io::Result<Vec<Port>> {
    let mut ports = Vec::new();
    // The TCP state filter also excludes UDP when both are queried together.
    for args in [&["-iTCP", "-sTCP:LISTEN"][..], &["-iUDP"]] {
        let output = Command::new("lsof")
            .args(["-nP", "-FpcPn"])
            .args(args)
            .output()?;
        // lsof exits with status 1 when no sockets match.
        if !output.status.success()
            && !(output.status.code() == Some(1) && output.stderr.is_empty())
        {
            return Err(io::Error::other(
                String::from_utf8_lossy(&output.stderr).trim(),
            ));
        }
        ports.extend(parse_lsof(&String::from_utf8_lossy(&output.stdout)));
    }
    Ok(ports)
}

fn parse_lsof(output: &str) -> Vec<Port> {
    let mut ports = Vec::new();
    let mut pid = 0;
    let mut name = "unknown";
    let mut protocol = "";
    for line in output.lines() {
        let Some((field, value)) = line.split_at_checked(1) else {
            continue;
        };
        match field {
            "p" => {
                pid = value.parse().unwrap_or(0);
                name = "unknown";
                protocol = "";
            }
            "c" => name = value,
            "P" => protocol = value,
            "n" if pid != 0 && matches!(protocol, "TCP" | "UDP") => {
                let local = value.split("->").next().unwrap_or(value);
                let Some((_, port)) = local.rsplit_once(':') else {
                    continue;
                };
                let Ok(port_number) = port.parse() else {
                    continue;
                };
                ports.push(Port {
                    port_number,
                    protocol: protocol.to_ascii_lowercase(),
                    state: if protocol == "TCP" {
                        "LISTEN"
                    } else {
                        "UNCONN"
                    }
                    .into(),
                    pid,
                    process_name: name.into(),
                });
            }
            _ => {}
        }
    }
    ports
}

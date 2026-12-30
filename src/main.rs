use prettytable::{Cell, Row, Table};
use std::collections::HashSet;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::get_open_ports;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos::get_open_ports;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::get_open_ports;

#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix::{elevate, terminate};
#[cfg(windows)]
use windows::{elevate, terminate};

#[cfg(test)]
mod tests {
    use super::get_open_ports;
    use std::net::{TcpListener, UdpSocket};

    #[test]
    fn lists_current_process_tcp_and_udp_sockets() {
        let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
        let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
        let ports = get_open_ports().unwrap();
        for (protocol, port) in [
            ("tcp", tcp.local_addr().unwrap().port()),
            ("udp", udp.local_addr().unwrap().port()),
        ] {
            assert!(
                ports.iter().any(|entry| {
                    entry.pid == std::process::id()
                        && entry.port_number == port
                        && entry.protocol == protocol
                        && !entry.process_name.is_empty()
                }),
                "Missing {protocol} port {port} for the current process"
            );
        }
    }
}

#[derive(Debug, Clone)]
struct Port {
    port_number: u16,
    protocol: String,
    state: String,
    pid: u32,
    process_name: String,
}

fn kill_process(pid: u32) -> String {
    match terminate(pid) {
        Ok(()) => format!("✓ Process {pid} killed"),
        Err(error) => format!("✗ Could not kill process {pid}: {error}"),
    }
}

fn kill_selected_ports(input: &str, ports: &[Port]) -> Vec<String> {
    let selection = input
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|token| !token.is_empty())
        .map(|token| match token.parse::<u16>() {
            Ok(port @ 1..=65535) => Ok(port),
            _ => Err(format!("Invalid port: {token} (use 1–65535)")),
        })
        .collect::<Result<Vec<_>, _>>();

    let selection = match selection {
        Ok(selection) if selection.is_empty() => return vec!["Enter at least one port".into()],
        Ok(selection) => selection,
        Err(error) => return vec![error],
    };

    let mut seen_ports = HashSet::new();
    let mut seen_pids = HashSet::new();
    let mut results = Vec::new();

    for port_number in selection {
        if !seen_ports.insert(port_number) {
            continue;
        }

        match ports
            .iter()
            .find(|p| p.port_number == port_number && p.pid != 0)
        {
            Some(port) if seen_pids.insert(port.pid) => results.push(kill_process(port.pid)),
            Some(_) => {}
            None => results.push(format!("No process found on port {port_number}")),
        }
    }

    results
}

fn print_ports_table(ports: &[Port]) {
    let mut seen = HashSet::new();
    let mut table = Table::new();

    table.add_row(Row::new(vec![
        Cell::new("PORT"),
        Cell::new("PROTOCOL"),
        Cell::new("STATE"),
        Cell::new("PID"),
        Cell::new("PROCESS"),
    ]));

    for port in ports {
        if port.pid == 0 {
            continue;
        }
        if !seen.insert(port.port_number) {
            continue;
        }
        table.add_row(Row::new(vec![
            Cell::new(&port.port_number.to_string()),
            Cell::new(&port.protocol),
            Cell::new(&port.state),
            Cell::new(&port.pid.to_string()),
            Cell::new(&port.process_name),
        ]));
    }

    table.printstd();
}

fn print_help() {
    #[cfg(windows)]
    let elevation = "Request administrator access in a new window";
    #[cfg(unix)]
    let elevation = "Run with sudo to see more processes";
    println!(
        "
🔍 Portainer — Port Manager

USAGE:
    portainer [OPTIONS]

OPTIONS:
    -s                          {elevation}
    -w, --watch <SECONDS>       Refreshes the list every N seconds
    -h, --help                  Shows this help

EXAMPLES:
    portainer                 Lists open ports and lets you kill by port
    portainer -s              Lists ports with elevated privileges
    portainer -s -w 3         Refreshes every 3 seconds with elevated privileges
"
    );
}

fn main() -> std::process::ExitCode {
    use std::process::ExitCode;
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "-s") {
        return match elevate() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Could not elevate privileges: {error}");
                ExitCode::FAILURE
            }
        };
    }

    let watch_secs = args
        .iter()
        .position(|a| a == "--watch" || a == "-w")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<u64>().ok());

    let mut results = Vec::new();
    loop {
        print!("\x1B[2J\x1B[1;1H");
        println!("🔍 Portainer\n");

        let mut ports = match get_open_ports() {
            Ok(ports) => ports,
            Err(error) => {
                eprintln!("Could not list ports: {error}");
                return ExitCode::FAILURE;
            }
        };
        ports.sort_by_key(|p| p.port_number);
        print_ports_table(&ports);

        match watch_secs {
            Some(secs) => {
                println!("\nRefreshing in {}s... (Ctrl+C to exit)", secs);
                std::thread::sleep(std::time::Duration::from_secs(secs));
            }
            None => {
                if !results.is_empty() {
                    println!();
                    for result in &results {
                        println!("{result}");
                    }
                }
                println!("\nEnter ports to force-kill the listed processes (spaces or commas).");
                println!("Press Enter on an empty line to exit.");

                let mut input = String::new();
                if let Err(error) = std::io::stdin().read_line(&mut input) {
                    eprintln!("Error reading ports: {error}");
                    return ExitCode::FAILURE;
                }
                let input = input.trim();

                if input.is_empty() {
                    println!("👋 Exiting...");
                    return ExitCode::SUCCESS;
                }

                results = kill_selected_ports(input, &ports);
            }
        }
    }
}

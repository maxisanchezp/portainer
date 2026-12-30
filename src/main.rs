use prettytable::{Cell, Row, Table};
use std::collections::HashSet;
use std::process::Command;

#[derive(Debug, Clone)]
struct Port {
    port_number: u16,
    protocol: String,
    state: String,
    pid: u32,
    process_name: String,
}

fn get_open_ports() -> Vec<Port> {
    let output = Command::new("ss")
        .args(&["-tulnp"])
        .output();

    let mut ports = Vec::new();

    match output {
        Ok(result) => {
            // Skip the header row printed by ss.
            for line in String::from_utf8_lossy(&result.stdout).lines().skip(1) {
                if let Some(port) = parse_port_line(line) {
                    ports.push(port);
                }
            }
        }
        Err(_) => println!("Error running ss command"),
    }
    ports
}

fn extract_process_info(process_str: &str) -> (u32, String) {
    if process_str.is_empty() || process_str == "" {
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
        let end = after.find(|c: char|!c.is_ascii_digit()).unwrap_or(after.len());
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
    let port_str = addr_port.rsplit(':').next().unwrap_or("0");
    let port_number: u16  = port_str.parse().unwrap_or(0);
    let process_str = parts.get(6).unwrap_or(&"-");
    let (pid, process_name) = extract_process_info(process_str);

    Some(Port {
        port_number,
        protocol: parts[0].to_string(),
        state: parts[1].to_string(),
        pid,
        process_name,
    })
}

fn kill_process(pid: u32) -> String {
    let result = Command::new("kill").arg("-9").arg(pid.to_string()).output();

    match result {
        Ok(output) if output.status.success() => format!("✓ Process {pid} killed"),
        Ok(output) => {
            let err = String::from_utf8_lossy(&output.stderr);
            format!("✗ Could not kill process {pid}: {}", err.trim())
        }
        Err(e) => format!("✗ Could not run kill for process {pid}: {e}"),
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

fn ensure_sudo() {
    let is_root = Command::new("id")
        .arg("-u")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "0")
        .unwrap_or(false);

    if !is_root {
        let args: Vec<String> = std::env::args().collect();
        let current_exe = std::env::current_exe().expect("Cannot get current executable path");
        Command::new("sudo")
            .arg(current_exe)
            .args(&args[1..]) // Skip the executable name.
            .status()
            .expect("Error running sudo");
        std::process::exit(0);
    }
}

fn print_ports_table(ports: &Vec<Port>) {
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
        if port.pid == 0 { continue; }
        if !seen.insert(port.port_number) { continue; }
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
    println!("
🔍 Portainer — Port Manager

USAGE:
    portainer [OPTIONS]

OPTIONS:
    -s                          Run with sudo to see more processes
    -w, --watch <SECONDS>       Refreshes the list every N seconds
    -h, --help                  Shows this help

EXAMPLES:
    portainer                 Lists open ports and lets you kill by port
    portainer -s              Lists ports with elevated privileges
    portainer -s -w 3         Refreshes every 3 seconds with sudo
");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return;
    }

    if args.iter().any(|a| a == "-s") {
        ensure_sudo();
    }

    let watch_secs = args.iter()
        .position(|a| a == "--watch" || a == "-w")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<u64>().ok());

    let mut results = Vec::new();
    loop {
        print!("\x1B[2J\x1B[1;1H");
        println!("🔍 Portainer\n");

        let mut ports = get_open_ports();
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
                    return;
                }
                let input = input.trim();

                if input.is_empty() {
                    println!("👋 Exiting...");
                    return;
                }

                results = kill_selected_ports(input, &ports);
            }
        }
    }
}

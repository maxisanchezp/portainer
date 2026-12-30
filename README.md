# Portainer

Portainer is a Rust command-line tool for Linux, macOS, and Windows. It shows which processes are listening on TCP ports or bound to UDP ports. You can watch the list update or free a port by stopping the process that owns it.

## Requirements

- Rust 1.85 or later with Cargo
- Linux with `ss` (from `iproute2`) and `kill` available on your PATH
- macOS with `lsof` and `kill` available on your PATH
- Windows uses the built-in IP Helper and process APIs

## Build and run

```sh
git clone https://github.com/maxisanchezp/portainer.git
cd portainer
cargo build --release --locked
```

On Linux and macOS:

```sh
./target/release/portainer --watch 3
```

On Windows in PowerShell:

```powershell
.\target\release\portainer.exe --watch 3
```

Watch mode refreshes the table every three seconds. Press **Ctrl+C** to exit. Use `-w` as a shortcut for `--watch` and choose a positive number of seconds.

## Free a port

Start an interactive session by running the executable above without `--watch 3`. The table shows the port, protocol, socket state, process ID (PID), and process name.

**Check the PID and process name before pressing Enter.** Portainer immediately forces termination with `SIGKILL` on Linux and macOS or `TerminateProcess` on Windows. The process cannot save pending work or clean up. Stopping it also affects any other ports it serves.

1. Find the process you want to stop in the table.
2. Enter its port number, such as `3000`. For several ports, use spaces or commas, such as `3000, 8080`.
3. Press Enter to stop the selected processes and refresh the table. Press Enter on an empty line to quit.

Portainer shows the first process with a visible PID for each numeric port. If several sockets share a port, check the table again after each action. Each selected PID receives at most one termination request per submission.

## Process visibility

Portainer skips sockets whose PIDs are hidden from your user. When it can see the PID but cannot read the process name, it displays `unknown`.

Use `-s` to run the entire program with elevated privileges, including termination requests in interactive mode.

- Linux and macOS use `sudo`. Run `./target/release/portainer -s -w 3` to watch with elevated privileges.
- Windows requests administrator access through User Account Control and opens a new console. Run `.\target\release\portainer.exe -s -w 3` in PowerShell.

Run the executable with `--help` for the full list of options.

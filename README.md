# Portainer

Portainer is a Rust command-line tool for Linux. It shows which processes are listening on TCP ports or bound to UDP ports. You can watch the list update or free a port by stopping the process that owns it.

## Requirements

- Linux with `ss` (from `iproute2`) and `kill` available on your PATH
- Rust 1.85 or later with Cargo
- `sudo` for the optional `-s` flag

## Build and run

```sh
git clone https://github.com/maxisanchezp/portainer.git
cd portainer
cargo build --release --locked
./target/release/portainer --watch 3
```

Watch mode refreshes the table every three seconds. Press **Ctrl+C** to exit. Use `-w` as a shortcut for `--watch` and choose a positive number of seconds.

## Free a port

Start an interactive session with `./target/release/portainer`. The table shows the port, protocol, socket state, process ID (PID), and process name.

**Check the PID and process name before pressing Enter.** Portainer sends `SIGKILL` immediately, without confirmation. The process cannot save pending work or clean up. Stopping it also affects any other ports it serves.

1. Find the process you want to stop in the table.
2. Enter its port number, such as `3000`. For several ports, use spaces or commas, such as `3000, 8080`.
3. Press Enter to stop the selected processes and refresh the table. Press Enter on an empty line to quit.

Portainer shows the first process with a visible PID for each numeric port. If several sockets share a port, check the table again after each action. Each selected PID receives at most one signal per submission.

## Process visibility

Run `./target/release/portainer -s -w 3` to watch with elevated privileges. Portainer skips sockets whose PIDs are hidden from your user. The `-s` flag runs the entire program through `sudo`, including any termination requests in interactive mode.

Run `./target/release/portainer --help` for the full list of options.

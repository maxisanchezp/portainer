use crate::Port;
use std::collections::HashMap;
use std::ffi::c_void;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR, WAIT_FAILED};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID,
    MIB_UDP6ROW_OWNER_PID, MIB_UDPROW_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER, UDP_TABLE_OWNER_PID,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows_sys::Win32::System::Threading::{
    INFINITE, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub fn get_open_ports() -> io::Result<Vec<Port>> {
    let mut ports = Vec::new();
    let mut names = HashMap::new();
    // Each address family has a different row layout, but the owner and port fields agree.
    macro_rules! collect {
        ($query:ident, $family:ident, $class:ident, $row:ty, $protocol:literal, $state:literal) => {
            for row in read_table::<$row>($query, $family, $class)? {
                let pid = row.dwOwningPid;
                let port_number = u16::from_be(row.dwLocalPort as u16);
                if pid == 0 || port_number == 0 {
                    continue;
                }
                let name = names.entry(pid).or_insert_with(|| process_name(pid));
                ports.push(Port {
                    port_number,
                    protocol: $protocol.into(),
                    state: $state.into(),
                    pid,
                    process_name: name.clone(),
                });
            }
        };
    }
    collect!(
        GetExtendedTcpTable,
        AF_INET,
        TCP_TABLE_OWNER_PID_LISTENER,
        MIB_TCPROW_OWNER_PID,
        "tcp",
        "LISTEN"
    );
    collect!(
        GetExtendedTcpTable,
        AF_INET6,
        TCP_TABLE_OWNER_PID_LISTENER,
        MIB_TCP6ROW_OWNER_PID,
        "tcp",
        "LISTEN"
    );
    collect!(
        GetExtendedUdpTable,
        AF_INET,
        UDP_TABLE_OWNER_PID,
        MIB_UDPROW_OWNER_PID,
        "udp",
        "UNCONN"
    );
    collect!(
        GetExtendedUdpTable,
        AF_INET6,
        UDP_TABLE_OWNER_PID,
        MIB_UDP6ROW_OWNER_PID,
        "udp",
        "UNCONN"
    );
    Ok(ports)
}

type TableQuery = unsafe extern "system" fn(*mut c_void, *mut u32, i32, u32, i32, u32) -> u32;

fn read_table<T: Copy>(query: TableQuery, family: u16, class: i32) -> io::Result<Vec<T>> {
    let mut size = 0;
    let mut buffer = Vec::<u32>::new();
    loop {
        let data = if buffer.is_empty() {
            std::ptr::null_mut()
        } else {
            buffer.as_mut_ptr().cast()
        };
        // The API takes a byte count and reports the required size if the table grows.
        let status = unsafe { query(data, &mut size, 0, family.into(), class, 0) };
        match status {
            ERROR_INSUFFICIENT_BUFFER => buffer.resize((size as usize).div_ceil(4), 0),
            NO_ERROR => break,
            code => return Err(io::Error::from_raw_os_error(code as i32)),
        }
    }
    // All four MIB tables start with a DWORD count followed by the corresponding rows.
    let count = buffer.first().copied().unwrap_or(0) as usize;
    if size < 4 || count > (size as usize - 4) / size_of::<T>() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid socket table",
        ));
    }
    let rows = buffer[1..].as_ptr().cast::<T>();
    // The callers supply the matching integer-only MIB row type. The size check bounds every read.
    Ok((0..count)
        .map(|index| unsafe { rows.add(index).read_unaligned() })
        .collect())
}

fn open_process(pid: u32, access: u32) -> io::Result<OwnedHandle> {
    let handle = unsafe { OpenProcess(access, 0, pid) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

fn process_name(pid: u32) -> String {
    let Ok(process) = open_process(pid, PROCESS_QUERY_LIMITED_INFORMATION) else {
        return "unknown".into();
    };
    let mut path = vec![0; 32768];
    let mut length = path.len() as u32;
    let success = unsafe {
        QueryFullProcessImageNameW(process.as_raw_handle(), 0, path.as_mut_ptr(), &mut length)
    };
    if success == 0 {
        return "unknown".into();
    }
    String::from_utf16_lossy(&path[..length as usize])
        .rsplit('\\')
        .next()
        .unwrap_or("unknown")
        .into()
}

pub fn terminate(pid: u32) -> io::Result<()> {
    let process = open_process(pid, PROCESS_TERMINATE)?;
    if unsafe { TerminateProcess(process.as_raw_handle(), 1) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn elevate() -> io::Result<()> {
    let path: Vec<u16> = std::env::current_exe()?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let args = std::env::args()
        .skip(1)
        .filter(|arg| arg != "-s")
        .collect::<Vec<_>>()
        .join(" ");
    let parameters: Vec<u16> = args.encode_utf16().chain([0]).collect();
    let mut launch = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: windows_sys::w!("runas"),
        lpFile: path.as_ptr(),
        lpParameters: parameters.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // The UTF-16 strings remain alive during the UAC request.
    if unsafe { ShellExecuteExW(&mut launch) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if !launch.hProcess.is_null() {
        let child = unsafe { OwnedHandle::from_raw_handle(launch.hProcess) };
        if unsafe { WaitForSingleObject(child.as_raw_handle(), INFINITE) } == WAIT_FAILED {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

//! Loopback `cloud-gateway` sidecar discovery and lifecycle guard (`D-026` / `GW-T09`).
//! Ensures native desktop launches connect to `127.0.0.1:18088` whether Docker Compose is running
//! or standalone `cloud-gateway` must be spawned from the sibling release directory.

use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

/// Default loopback bind address expected by the embedded Polemos C4ISR & Coalition Lab UI.
pub const DEFAULT_LOCAL_GATEWAY_BIND: &str = "127.0.0.1:18088";

/// RAII guard owning an optional child `cloud-gateway` process spawned by `desktop-tauri`.
pub struct GatewaySidecarGuard {
    child: Mutex<Option<Child>>,
    spawned_by_shell: bool,
}

impl std::fmt::Debug for GatewaySidecarGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GatewaySidecarGuard")
            .field("spawned_by_shell", &self.spawned_by_shell)
            .finish_non_exhaustive()
    }
}

impl GatewaySidecarGuard {
    pub const fn external() -> Self {
        Self {
            child: Mutex::new(None),
            spawned_by_shell: false,
        }
    }

    pub const fn spawned(child: Child) -> Self {
        Self {
            child: Mutex::new(Some(child)),
            spawned_by_shell: true,
        }
    }

    pub const fn was_spawned_by_shell(&self) -> bool {
        self.spawned_by_shell
    }
}

impl Drop for GatewaySidecarGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.child.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

/// Probes whether a loopback TCP listener is already accepting connections at `addr`.
pub fn is_loopback_gateway_reachable(addr: SocketAddr, timeout: Duration) -> bool {
    addr.ip().is_loopback() && TcpStream::connect_timeout(&addr, timeout).is_ok()
}

/// Resolves the sibling `cloud-gateway` executable adjacent to `desktop-tauri`.
pub fn resolve_sibling_gateway_binary(desktop_exe: &Path) -> PathBuf {
    let bin_name = if cfg!(windows) {
        "cloud-gateway.exe"
    } else {
        "cloud-gateway"
    };
    desktop_exe
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(bin_name)
}

/// Resolves the workspace/application root from `desktop_exe` (`target/<profile>/desktop-tauri`) or `current_dir`.
pub fn resolve_workspace_root(desktop_exe: &Path) -> PathBuf {
    if let Some(candidate) = desktop_exe
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
    {
        if candidate
            .join("data")
            .join("bundled")
            .join("manifest.json")
            .is_file()
        {
            return candidate.to_path_buf();
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Ensures `bind_addr` is reachable on loopback, spawning sibling `cloud-gateway` if needed.
pub fn ensure_local_gateway_running(
    bind_addr: SocketAddr,
    desktop_exe: &Path,
    working_root: &Path,
) -> GatewaySidecarGuard {
    if !bind_addr.ip().is_loopback() {
        return GatewaySidecarGuard::external();
    }
    if is_loopback_gateway_reachable(bind_addr, Duration::from_millis(120)) {
        return GatewaySidecarGuard::external();
    }
    let gateway_bin = resolve_sibling_gateway_binary(desktop_exe);
    if !gateway_bin.is_file() {
        return GatewaySidecarGuard::external();
    }

    let mut cmd = Command::new(gateway_bin);
    cmd.current_dir(working_root)
        .env("POLEMOS_GATEWAY_BIND", bind_addr.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW_FLAG: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW_FLAG);
    }

    let Ok(child) = cmd.spawn() else {
        return GatewaySidecarGuard::external();
    };
    for _ in 0..15 {
        if is_loopback_gateway_reachable(bind_addr, Duration::from_millis(80)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    GatewaySidecarGuard::spawned(child)
}

use anyhow::{Context, Result};
use std::collections::HashMap;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

/// Version of the bundled iperf3 binary
const IPERF3_VERSION: &str = "3.21";

/// Time to wait after spawn to detect immediate failures (port conflict, etc.)
const SPAWN_HEALTHCHECK_DELAY: std::time::Duration = std::time::Duration::from_millis(300);

/// Graceful shutdown timeout: send SIGTERM, wait this long, then SIGKILL
const GRACEFUL_SHUTDOWN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

/// Embedded iperf3 binaries for each platform
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const IPERF3_BINARY: &[u8] = include_bytes!("../../../../vendor/iperf3/iperf3-3.21-linux-amd64");

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const IPERF3_BINARY: &[u8] = include_bytes!("../../../../vendor/iperf3/iperf3-3.21-linux-arm64");

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const IPERF3_BINARY: &[u8] = include_bytes!("../../../../vendor/iperf3/iperf3-3.21-macos-arm64");

/// Get the temporary directory path for iperf3 binary
fn get_iperf3_temp_dir() -> PathBuf {
    let base = std::env::temp_dir();
    base.join(format!("dping-iperf3-v{}", IPERF3_VERSION))
}

/// Get the path to the iperf3 binary in temp directory
fn get_iperf3_binary_path() -> PathBuf {
    get_iperf3_temp_dir().join("iperf3")
}

/// Extract the embedded iperf3 binary to temp directory.
///
/// Security considerations (the server often runs as root, so a planted
/// binary would mean local privilege escalation):
///   * the temp directory is created owner-only (`0700`) — if another local
///     user pre-created it, tightening permissions fails and we abort rather
///     than execute their binary;
///   * an existing binary is trusted only if it is a regular file (not a
///     symlink) whose bytes exactly match the embedded copy;
///   * the binary is written via a temp file + atomic rename so a concurrent
///     process never observes a partially-written executable.
fn extract_iperf3_binary() -> Result<PathBuf> {
    let temp_dir = get_iperf3_temp_dir();
    let binary_path = get_iperf3_binary_path();

    std::fs::create_dir_all(&temp_dir)
        .with_context(|| format!("Failed to create temp directory: {:?}", temp_dir))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&temp_dir, std::fs::Permissions::from_mode(0o700)).with_context(
            || {
                format!(
                    "Failed to secure temp directory {:?} (owned by another user?)",
                    temp_dir
                )
            },
        )?;
    }

    // Decide whether the on-disk binary can be trusted as-is.
    let needs_write = match std::fs::symlink_metadata(&binary_path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_file() {
                let _ = std::fs::remove_file(&binary_path);
                true
            } else {
                match std::fs::read(&binary_path) {
                    Ok(existing) => existing != IPERF3_BINARY,
                    Err(_) => true,
                }
            }
        }
        Err(_) => true,
    };

    if needs_write {
        let tmp_path = temp_dir.join(format!(".iperf3.tmp.{}", std::process::id()));
        std::fs::write(&tmp_path, IPERF3_BINARY)
            .with_context(|| format!("Failed to write iperf3 binary to {:?}", tmp_path))?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o700))
                .with_context(|| "Failed to set executable permissions")?;
        }

        std::fs::rename(&tmp_path, &binary_path)
            .with_context(|| format!("Failed to install iperf3 binary to {:?}", binary_path))?;

        tracing::info!("Extracted iperf3 v{} to {:?}", IPERF3_VERSION, binary_path);
    }

    Ok(binary_path)
}

/// Manages iperf3 server processes
pub struct Iperf3Manager {
    processes: Arc<Mutex<HashMap<u16, Child>>>,
}

impl Iperf3Manager {
    pub fn new() -> Self {
        Self {
            processes: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Lock the process map, recovering from mutex poisoning instead of
    /// panicking (a poisoned lock must not take down the whole server).
    fn lock_processes(&self) -> std::sync::MutexGuard<'_, HashMap<u16, Child>> {
        self.processes.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Start iperf3 servers on configured ports.
    /// `ipv6_supported`: if false, binds iperf3 to 0.0.0.0 (IPv4-only) instead of [::] (dual-stack).
    pub async fn start_servers(&self, ports: &[u16], ipv6_supported: bool) -> Result<()> {
        if ports.is_empty() {
            tracing::info!("iperf3 server disabled (no ports configured)");
            return Ok(());
        }

        // Check if iperf3 binary is bundled for this platform
        #[cfg(not(any(
            all(target_os = "linux", target_arch = "x86_64"),
            all(target_os = "linux", target_arch = "aarch64"),
            all(target_os = "macos", target_arch = "aarch64")
        )))]
        {
            tracing::warn!("iperf3 binary not bundled for this platform, skipping iperf3 server");
            return Ok(());
        }

        // Extract binary if needed
        #[cfg(any(
            all(target_os = "linux", target_arch = "x86_64"),
            all(target_os = "linux", target_arch = "aarch64"),
            all(target_os = "macos", target_arch = "aarch64")
        ))]
        {
            let binary_path = extract_iperf3_binary()?;

            for &port in ports {
                match self
                    .spawn_and_verify(&binary_path, port, ipv6_supported)
                    .await
                {
                    Ok(child) => {
                        self.lock_processes().insert(port, child);
                    }
                    Err(e) => {
                        tracing::error!("Failed to start iperf3 server on port {}: {}", port, e);
                    }
                }
            }
        }

        Ok(())
    }

    /// Spawn an iperf3 server and verify it started successfully.
    /// Instead of pre-checking port availability (TOCTOU race), we spawn iperf3
    /// and check if it's still alive after a brief delay.
    async fn spawn_and_verify(
        &self,
        binary_path: &Path,
        port: u16,
        ipv6_supported: bool,
    ) -> Result<Child> {
        let port_str = port.to_string();
        let mut args = vec!["-s", "-p", port_str.as_str()];
        let bind_addr = if !ipv6_supported {
            // IPv6 not available: force IPv4-only binding
            args.push("-B");
            args.push("0.0.0.0");
            "0.0.0.0"
        } else {
            "[::]"
        };

        let mut cmd = Command::new(binary_path);
        cmd.args(&args).stdout(Stdio::null());

        // Send stderr to a per-port log file instead of a pipe: a piped stderr
        // that nobody drains fills its 64 KiB kernel buffer and then *blocks
        // the child on write*, silently hanging the iperf3 server. The log file
        // also gives us the error message when iperf3 exits immediately.
        let log_path = std::env::temp_dir().join(format!("dping-iperf3-port-{}.log", port));
        match std::fs::File::create(&log_path) {
            Ok(f) => cmd.stderr(Stdio::from(f)),
            Err(_) => cmd.stderr(Stdio::null()),
        };

        // On Unix, create a new session/process group so that:
        // 1. If the parent (dping-server) is killed, the child won't become an orphan
        //    that's hard to clean up — its PGID makes it identifiable.
        // 2. We can kill the entire process group on shutdown (kill(-pgid, SIGTERM)).
        // (setsid is async-signal-safe; no allocation happens inside pre_exec.)
        #[cfg(unix)]
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }

        let mut child = cmd.spawn().with_context(|| {
            format!(
                "Failed to spawn iperf3 on port {} (bind {})",
                port, bind_addr
            )
        })?;

        // Wait briefly, then check if iperf3 is still running.
        // If it exited immediately, the port is likely in use or bind failed.
        tokio::time::sleep(SPAWN_HEALTHCHECK_DELAY).await;

        match child.try_wait() {
            Ok(Some(status)) => {
                // Process exited already — read the stderr log for the reason
                let stderr_output = std::fs::read_to_string(&log_path).unwrap_or_default();
                let stderr_trimmed = stderr_output.trim();
                anyhow::bail!(
                    "iperf3 exited immediately on port {} (exit code: {:?}).{}{}",
                    port,
                    status.code(),
                    if stderr_trimmed.is_empty() {
                        ""
                    } else {
                        " stderr: "
                    },
                    stderr_trimmed
                );
            }
            Ok(None) => {
                // Still running — good
                tracing::info!(
                    "Started iperf3 server on port {} (bind {})",
                    port,
                    bind_addr
                );
                Ok(child)
            }
            Err(e) => {
                anyhow::bail!("Failed to check iperf3 status on port {}: {}", port, e);
            }
        }
    }

    /// Stop all iperf3 server processes with graceful shutdown.
    /// Each iperf3 runs in its own process group (via setsid()), so we send
    /// SIGTERM/SIGKILL to the entire process group to catch any child processes.
    pub fn stop_all(&self) {
        let mut processes = self.lock_processes();
        tracing::info!(
            "stop_all() called, {} iperf3 processes to clean up",
            processes.len()
        );

        // Phase 1: Send SIGTERM to all process groups
        for (port, child) in processes.iter_mut() {
            let pid = child.id() as i32;
            tracing::info!("Processing iperf3 on port {} (pid {})", port, pid);
            #[cfg(unix)]
            {
                // Kill the entire process group (negative pid = process group)
                // This catches iperf3 and any children it may have spawned
                let ret = unsafe { libc::kill(-pid, libc::SIGTERM) };
                if ret == -1 {
                    let err = std::io::Error::last_os_error();
                    tracing::warn!(
                        "Failed to SIGTERM process group {} on port {}: {}",
                        pid,
                        port,
                        err
                    );
                    // Try killing individual process as fallback
                    unsafe {
                        libc::kill(pid, libc::SIGTERM);
                    }
                } else {
                    tracing::info!(
                        "Sent SIGTERM to iperf3 process group on port {} (pgid {})",
                        port,
                        pid
                    );
                }
            }
            #[cfg(not(unix))]
            {
                let _ = child.kill();
                tracing::info!("Killed iperf3 on port {} (pid {})", port, pid);
            }
        }

        // Phase 2: Wait for graceful exit
        let deadline = std::time::Instant::now() + GRACEFUL_SHUTDOWN_TIMEOUT;
        let total = processes.len();
        loop {
            let mut exited_count = 0;
            for child in processes.values_mut() {
                if child.try_wait().ok().flatten().is_some() {
                    exited_count += 1;
                }
            }
            if exited_count == total {
                tracing::info!("All {} iperf3 processes exited gracefully", total);
                break;
            }
            if std::time::Instant::now() >= deadline {
                tracing::warn!(
                    "Timeout waiting for iperf3 processes, {}/{} exited",
                    exited_count,
                    total
                );
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }

        // Phase 3: Force-kill any remaining process groups
        for (port, child) in processes.iter_mut() {
            match child.try_wait() {
                Ok(Some(status)) => {
                    tracing::info!(
                        "iperf3 on port {} already exited with status: {:?}",
                        port,
                        status
                    );
                }
                _ => {
                    let pid = child.id() as i32;
                    tracing::warn!(
                        "iperf3 on port {} (pid {}) still running, force-killing",
                        port,
                        pid
                    );
                    #[cfg(unix)]
                    {
                        unsafe {
                            libc::kill(-pid, libc::SIGKILL);
                        }
                    }
                    #[cfg(not(unix))]
                    {
                        let _ = child.kill();
                    }
                    tracing::info!(
                        "Force-killed iperf3 process group on port {} (SIGTERM timeout)",
                        port
                    );
                    let _ = child.wait(); // Reap zombie
                }
            }
        }

        processes.clear();
    }
}

impl Drop for Iperf3Manager {
    fn drop(&mut self) {
        tracing::info!("Iperf3Manager::drop() called, cleaning up iperf3 processes...");
        self.stop_all();
    }
}

/// Check if iperf3 binary is bundled for this platform
pub fn is_iperf3_supported() -> bool {
    cfg!(any(
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "aarch64")
    ))
}

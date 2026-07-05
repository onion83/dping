//! Unix-specific shell implementation using libc for process management and user switching.

use dping::config::ShellServerConfig;
use dping::proto::{ShellContent, ShellItem};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Default maximum command execution timeout (30 seconds)
const DEFAULT_TIMEOUT_SECS: u64 = 30;

/// Global registry of running shell process group IDs for cleanup on exit.
/// Each entry is a PGID from `setsid()` — killing `-pgid` kills the entire group.
#[derive(Clone)]
pub struct ShellManager {
    active_pgids: Arc<Mutex<Vec<i32>>>,
}

impl ShellManager {
    pub fn new() -> Self {
        Self {
            active_pgids: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Execute a shell command with process group isolation and timeout.
    ///
    /// Each command runs in its own session/process group (via `setsid()`),
    /// so on server shutdown we can `kill(-pgid, SIGTERM/SIGKILL)` to clean up
    /// the entire subtree, including any children the command may have spawned.
    pub async fn execute_command(
        &self,
        config: &ShellServerConfig,
        command: &str,
        hostname: &str,
    ) -> anyhow::Result<ShellContent> {
        let start = Instant::now();
        let timeout_secs = config.timeout.unwrap_or(DEFAULT_TIMEOUT_SECS);
        let timeout_dur = Duration::from_secs(timeout_secs);

        tracing::info!("Executing shell command (timeout {}s): {}", timeout_secs, command);

        let mut cmd = tokio::process::Command::new("sh");
        cmd.arg("-c").arg(command);

        // Create a new session/process group for this command.
        // This ensures:
        // 1. If dping-server is killed, the child is identifiable by its PGID.
        // 2. We can kill the entire process group on cleanup (kill(-pgid, ...)).
        unsafe {
            // Get user info if configured
            let user_info = if let Some(ref user) = config.user {
                let user_cstr = std::ffi::CString::new(user.as_str())
                    .map_err(|_| anyhow::anyhow!("Invalid user name"))?;
                let pwd = libc::getpwnam(user_cstr.as_ptr());
                if pwd.is_null() {
                    return Err(anyhow::anyhow!("User '{}' not found", user));
                }
                let uid = (*pwd).pw_uid;
                let gid = (*pwd).pw_gid;
                let home = if (*pwd).pw_dir.is_null() {
                    "/tmp".to_string()
                } else {
                    std::ffi::CStr::from_ptr((*pwd).pw_dir)
                        .to_string_lossy()
                        .into_owned()
                };
                Some((uid, gid, home))
            } else {
                None
            };

            cmd.pre_exec(move || {
                // Redirect stdin to /dev/null to prevent child from inheriting
                // any input pipe (which could cause hangs)
                let devnull = std::ffi::CString::new("/dev/null").unwrap();
                let fd = libc::open(devnull.as_ptr(), libc::O_RDONLY);
                if fd >= 0 {
                    libc::dup2(fd, 0); // stdin = /dev/null
                    libc::close(fd);
                }

                // Create new session/process group FIRST (while still root)
                libc::setsid();

                // Switch user if configured
                if let Some((uid, gid, home)) = &user_info {
                    // Change to a safe directory first (while still root)
                    // Try /tmp first, then user's home, then /var/empty
                    let safe_dirs = ["/tmp", home.as_str(), "/var/empty"];
                    let mut target_dir = "/tmp";
                    for dir in &safe_dirs {
                        let dir_cstr = std::ffi::CString::new(*dir)
                            .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid directory"))?;
                        if libc::chdir(dir_cstr.as_ptr()) == 0 {
                            target_dir = dir;
                            break;
                        }
                    }
                    
                    // IMPORTANT: Use libc::setenv instead of std::env::set_var!
                    // std::env::set_var uses Rust's internal environment lock which
                    // can deadlock after fork() in multi-threaded programs (tokio).
                    // libc::setenv uses glibc's lock which is properly reset after fork.
                    let pwd_cstr = std::ffi::CString::new("PWD").unwrap();
                    let pwd_val = std::ffi::CString::new(target_dir).unwrap();
                    libc::setenv(pwd_cstr.as_ptr(), pwd_val.as_ptr(), 1);
                    
                    let home_cstr = std::ffi::CString::new("HOME").unwrap();
                    let home_val = std::ffi::CString::new(home.as_str())
                        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid home"))?;
                    libc::setenv(home_cstr.as_ptr(), home_val.as_ptr(), 1);
                    
                    // Set GID first (requires root)
                    if libc::setgid(*gid) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    // Set UID (requires root)
                    if libc::setuid(*uid) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                }
                
                Ok(())
            });
        }

        #[allow(unused_mut)]
        let mut child = cmd
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()?;

        // Register PGID for cleanup. On Unix, after setsid(), the child's PID
        // becomes its own PGID (process group ID = session ID = PID).
        let child_pid = child.id().unwrap_or(0) as i32;
        if child_pid > 0 {
            let mut pgids = self.active_pgids.lock().unwrap();
            pgids.push(child_pid);
            drop(pgids);
        }

        // Wait for the command with timeout
        let output = match tokio::time::timeout(timeout_dur, child.wait_with_output()).await {
            Ok(result) => result?,
            Err(_) => {
                // Timeout: kill the entire process group
                tracing::warn!(
                    "Shell command timed out after {}s, killing process group {}",
                    timeout_secs, child_pid
                );
                unsafe {
                    libc::kill(-child_pid, libc::SIGTERM);
                    // Give it a moment, then force kill
                    std::thread::sleep(Duration::from_millis(200));
                    libc::kill(-child_pid, libc::SIGKILL);
                }
                // Remove from active list
                self.remove_pgid(child_pid);
                anyhow::bail!("Command timed out after {} seconds", timeout_secs);
            }
        };

        // Remove from active list
        self.remove_pgid(child_pid);

        let duration_ms = start.elapsed().as_millis() as u64;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let exit_code = output.status.code().unwrap_or(-1);

        if exit_code != 0 {
            tracing::warn!("Shell command exited with code {}: {}", exit_code, stderr);
        } else {
            tracing::debug!("Shell command completed in {}ms", duration_ms);
        }

        let item = ShellItem {
            endpoint: hostname.to_string(),
            command: command.to_string(),
            stdout,
            stderr,
            exit_code,
            duration_ms,
        };

        Ok(ShellContent {
            command: command.to_string(),
            items: vec![item],
            total: 1,
            success_count: if exit_code == 0 { 1 } else { 0 },
            fail_count: if exit_code != 0 { 1 } else { 0 },
        })
    }

    fn remove_pgid(&self, pgid: i32) {
        let mut pgids = self.active_pgids.lock().unwrap();
        pgids.retain(|&p| p != pgid);
    }

    /// Kill all active shell process groups. Called during server shutdown.
    pub fn stop_all(&self) {
        let pgids = self.active_pgids.lock().unwrap();
        if pgids.is_empty() {
            return;
        }

        tracing::info!("Cleaning up {} active shell process groups", pgids.len());
        for &pgid in pgids.iter() {
            let ret = unsafe { libc::kill(-pgid, libc::SIGTERM) };
            if ret == -1 {
                tracing::warn!("Failed to SIGTERM shell process group {}: {}", pgid, std::io::Error::last_os_error());
            } else {
                tracing::info!("Sent SIGTERM to shell process group {}", pgid);
            }
        }
        // Give processes a moment to exit
        drop(pgids);
        std::thread::sleep(Duration::from_millis(500));

        // Force-kill any survivors
        let pgids = self.active_pgids.lock().unwrap();
        for &pgid in pgids.iter() {
            unsafe { libc::kill(-pgid, libc::SIGKILL); }
            tracing::info!("Sent SIGKILL to shell process group {}", pgid);
        }
    }
}

impl Drop for ShellManager {
    fn drop(&mut self) {
        tracing::info!("ShellManager::drop() called, cleaning up shell processes...");
        self.stop_all();
    }
}
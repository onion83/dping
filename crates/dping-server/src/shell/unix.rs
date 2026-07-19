//! Unix-specific shell implementation using libc for process management and user switching.

use dping::config::ShellServerConfig;
use dping::proto::{ShellContent, ShellItem};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Default maximum command execution timeout (30 seconds)
const DEFAULT_TIMEOUT_SECS: u64 = 30;

/// Hard cap on captured stdout/stderr per stream. A runaway command (e.g.
/// `yes`) would otherwise fill the pipe-backed buffers with gigabytes of
/// output before the timeout fires, exhausting server memory.
const MAX_OUTPUT_BYTES: u64 = 4 * 1024 * 1024;

/// Global registry of running shell process group IDs for cleanup on exit.
/// Each entry is a PGID from `setsid()` — killing `-pgid` kills the entire group.
#[derive(Clone)]
pub struct ShellManager {
    active_pgids: Arc<Mutex<Vec<i32>>>,
}

/// Look up a user's uid/gid/home directory with the thread-safe `getpwnam_r`
/// (plain `getpwnam` returns a shared static buffer that races under a
/// multi-threaded runtime like tokio).
fn lookup_user(user: &str) -> anyhow::Result<(u32, u32, String)> {
    let user_cstr =
        std::ffi::CString::new(user).map_err(|_| anyhow::anyhow!("Invalid user name"))?;
    let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
    let mut result: *mut libc::passwd = std::ptr::null_mut();
    let mut buf = vec![0u8; 4096];
    let ret = unsafe {
        libc::getpwnam_r(
            user_cstr.as_ptr(),
            &mut pwd,
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            &mut result,
        )
    };
    if ret != 0 || result.is_null() {
        return Err(anyhow::anyhow!("User '{}' not found", user));
    }
    let home = if pwd.pw_dir.is_null() {
        "/tmp".to_string()
    } else {
        unsafe { std::ffi::CStr::from_ptr(pwd.pw_dir) }
            .to_string_lossy()
            .into_owned()
    };
    Ok((pwd.pw_uid, pwd.pw_gid, home))
}

/// Read a child output stream to end with a hard byte cap. When the cap is
/// hit the reader stops and drops the pipe; further writes from the child
/// then fail with EPIPE (or kill it via SIGPIPE), which is the desired
/// back-pressure for runaway output.
fn spawn_capped_reader<R>(stream: Option<R>) -> tokio::task::JoinHandle<Vec<u8>>
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut buf = Vec::new();
        if let Some(mut s) = stream {
            use tokio::io::AsyncReadExt;
            let _ = (&mut s).take(MAX_OUTPUT_BYTES).read_to_end(&mut buf).await;
        }
        buf
    })
}

impl ShellManager {
    pub fn new() -> Self {
        Self {
            active_pgids: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Lock the pgid list, recovering from mutex poisoning instead of
    /// panicking (a poisoned lock must not take down the whole server).
    fn lock_pgids(&self) -> MutexGuard<'_, Vec<i32>> {
        self.active_pgids.lock().unwrap_or_else(|e| e.into_inner())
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

        tracing::info!(
            "Executing shell command (timeout {}s): {}",
            timeout_secs,
            command
        );

        let mut cmd = tokio::process::Command::new("sh");
        cmd.arg("-c").arg(command);

        // Resolve the target user (thread-safe) *before* spawning.
        if let Some(ref user) = config.user {
            let (uid, gid, home) = lookup_user(user)?;
            // std/tokio apply uid/gid/current_dir/env in the child between fork
            // and exec using async-signal-safe operations. Doing the equivalent
            // by hand inside `pre_exec` (allocating CStrings, calling setenv)
            // is NOT fork-safe in a multi-threaded process and can deadlock.
            cmd.uid(uid).gid(gid).env("HOME", &home);
            // Choose a working directory the target user can actually access.
            let safe_dirs = ["/tmp", home.as_str(), "/var/empty"];
            let mut dir = "/tmp";
            for d in &safe_dirs {
                if std::path::Path::new(d).is_dir() {
                    dir = d;
                    break;
                }
            }
            cmd.current_dir(dir).env("PWD", dir);
        }

        // The CString is created up-front: nothing may allocate inside
        // `pre_exec` (only async-signal-safe syscalls are allowed there).
        let devnull = std::ffi::CString::new("/dev/null").expect("static string has no NUL");
        unsafe {
            cmd.pre_exec(move || {
                // Redirect stdin to /dev/null so the child cannot inherit any
                // input pipe (open/dup2/close/setsid are async-signal-safe).
                let fd = libc::open(devnull.as_ptr(), libc::O_RDONLY);
                if fd >= 0 {
                    libc::dup2(fd, 0);
                    libc::close(fd);
                }
                // Create new session/process group so the whole subtree can be
                // killed with kill(-pgid, ...).
                libc::setsid();
                Ok(())
            });
        }

        let mut child = cmd
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()?;

        // Register PGID for cleanup. On Unix, after setsid(), the child's PID
        // becomes its own PGID (process group ID = session ID = PID).
        let child_pid = child.id().unwrap_or(0) as i32;
        if child_pid > 0 {
            self.lock_pgids().push(child_pid);
        }

        // Drain stdout/stderr concurrently with a hard cap (see MAX_OUTPUT_BYTES).
        let out_task = spawn_capped_reader(child.stdout.take());
        let err_task = spawn_capped_reader(child.stderr.take());

        // Wait for the command with timeout
        let status = match tokio::time::timeout(timeout_dur, child.wait()).await {
            Ok(result) => result?,
            Err(_) => {
                // Timeout: kill the entire process group
                tracing::warn!(
                    "Shell command timed out after {}s, killing process group {}",
                    timeout_secs,
                    child_pid
                );
                unsafe {
                    libc::kill(-child_pid, libc::SIGTERM);
                }
                // Give it a moment, then force kill (async sleep — a blocking
                // std::thread::sleep would stall this tokio worker thread).
                tokio::time::sleep(Duration::from_millis(200)).await;
                unsafe {
                    libc::kill(-child_pid, libc::SIGKILL);
                }
                // Reap the child and drain the reader tasks.
                let _ = child.wait().await;
                let _ = out_task.await;
                let _ = err_task.await;
                self.remove_pgid(child_pid);
                anyhow::bail!("Command timed out after {} seconds", timeout_secs);
            }
        };

        let mut stdout_bytes = out_task.await.unwrap_or_default();
        let mut stderr_bytes = err_task.await.unwrap_or_default();
        if stdout_bytes.len() as u64 >= MAX_OUTPUT_BYTES {
            stdout_bytes.extend_from_slice(b"\n[stdout truncated at 4 MiB]");
        }
        if stderr_bytes.len() as u64 >= MAX_OUTPUT_BYTES {
            stderr_bytes.extend_from_slice(b"\n[stderr truncated at 4 MiB]");
        }

        // Remove from active list
        self.remove_pgid(child_pid);

        let duration_ms = start.elapsed().as_millis() as u64;
        let stdout = String::from_utf8_lossy(&stdout_bytes).to_string();
        let stderr = String::from_utf8_lossy(&stderr_bytes).to_string();
        let exit_code = status.code().unwrap_or(-1);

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
        self.lock_pgids().retain(|&p| p != pgid);
    }

    /// Kill all active shell process groups. Called during server shutdown.
    pub fn stop_all(&self) {
        let pgids = self.lock_pgids();
        if pgids.is_empty() {
            return;
        }

        tracing::info!("Cleaning up {} active shell process groups", pgids.len());
        for &pgid in pgids.iter() {
            let ret = unsafe { libc::kill(-pgid, libc::SIGTERM) };
            if ret == -1 {
                tracing::warn!(
                    "Failed to SIGTERM shell process group {}: {}",
                    pgid,
                    std::io::Error::last_os_error()
                );
            } else {
                tracing::info!("Sent SIGTERM to shell process group {}", pgid);
            }
        }
        // Give processes a moment to exit (sync sleep is fine here: stop_all
        // runs from Drop during runtime shutdown, not inside an async task).
        drop(pgids);
        std::thread::sleep(Duration::from_millis(500));

        // Force-kill any survivors
        let pgids = self.lock_pgids();
        for &pgid in pgids.iter() {
            unsafe {
                libc::kill(-pgid, libc::SIGKILL);
            }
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

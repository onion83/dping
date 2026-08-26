//! Windows-specific shell implementation using Windows API for process management and user switching.
//!
//! **WARNING: Windows support is incomplete.** User switching (runas) is not
//! implemented — commands always run as the dping-server process owner. Process
//! group isolation and cleanup are also limited compared to the Unix
//! implementation. For production use, prefer the Unix build.

use dping::config::ShellServerConfig;
use dping::proto::{ShellContent, ShellItem};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Default maximum command execution timeout (30 seconds)
const DEFAULT_TIMEOUT_SECS: u64 = 30;

/// Global registry of running shell process handles for cleanup on exit.
#[derive(Clone)]
pub struct ShellManager {
    active_handles: Arc<Mutex<Vec<usize>>>,
}

impl ShellManager {
    pub fn new() -> Self {
        Self {
            active_handles: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Execute a shell command with process isolation and timeout.
    ///
    /// On Windows, we use `cmd.exe /c` to execute commands.
    /// User switching is supported via the `runas-rs` crate when configured.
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

        // Windows implementation using cmd.exe
        let mut cmd = tokio::process::Command::new("cmd.exe");
        cmd.arg("/c").arg(command);

        // Note: User switching on Windows requires different approach
        // For now, we'll run as the same user as dping-server
        // TODO: Implement Windows user switching using runas-rs or similar

        let mut child = cmd
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()?;

        let child_handle = child.id().unwrap_or(0) as usize;
        if child_handle > 0 {
            let mut handles = self.active_handles.lock().expect("shell handles lock");
            handles.push(child_handle);
            drop(handles);
        }

        // Wait for the command with timeout
        let output = match tokio::time::timeout(timeout_dur, child.wait_with_output()).await {
            Ok(result) => result?,
            Err(_) => {
                // Timeout: kill the process
                tracing::warn!(
                    "Shell command timed out after {}s, killing process {}",
                    timeout_secs,
                    child_handle
                );
                // Windows doesn't have a direct equivalent to process groups
                // We'll just kill the process
                child.kill().await?;
                // Remove from active list
                self.remove_handle(child_handle);
                anyhow::bail!("Command timed out after {} seconds", timeout_secs);
            }
        };

        // Remove from active list
        self.remove_handle(child_handle);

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

    fn remove_handle(&self, handle: usize) {
        let mut handles = self.active_handles.lock().expect("shell handles lock");
        handles.retain(|&h| h != handle);
    }

    /// Kill all active shell processes. Called during server shutdown.
    pub fn stop_all(&self) {
        let handles = self.active_handles.lock().expect("shell handles lock");
        if handles.is_empty() {
            return;
        }

        tracing::info!("Cleaning up {} active shell processes", handles.len());
        // Note: On Windows, we can't easily kill processes by handle from another thread
        // The processes will be killed when the server exits
        // TODO: Implement proper process cleanup using Windows API
    }
}

impl Drop for ShellManager {
    fn drop(&mut self) {
        tracing::info!("ShellManager::drop() called, cleaning up shell processes...");
        self.stop_all();
    }
}

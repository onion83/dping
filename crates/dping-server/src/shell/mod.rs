//! Shell command execution module with cross-platform support.
//!
//! This module provides shell command execution with process isolation and user switching.
//! On Unix systems, it uses libc for process group management and user switching.
//! On Windows, it uses Windows API for process management.

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use unix::ShellManager;
#[cfg(windows)]
pub use windows::ShellManager;

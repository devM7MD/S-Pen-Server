//! Child-process management for the bundled `s-pen-server`.
//!
//! Spawns the server as a child, drains stdout/stderr into a log ring
//! buffer via mpsc, and exposes start/stop/state. Server binary lookup:
//! 1. `s-pen-server`(.exe) next to the app binary
//! 2. `../server/target/{release,debug}/s-pen-server` (dev layout)

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};

/// What the child is doing (displayed as a status pill).
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum ServerState {
    Stopped,
    Starting,
    Running,
}

pub struct LogEntry {
    pub text: String,
}

pub struct ServerProcess {
    child: Option<Child>,
    rx: Receiver<String>,
    logs: Vec<LogEntry>,
    max_logs: usize,
}

impl ServerProcess {
    pub fn new(max_logs: usize) -> Self {
        let (tx, rx) = mpsc::channel();
        // Keep the sender alive for the lifetime of the process so the
        // receiver never sees a disconnected channel.
        std::mem::forget(tx);
        Self {
            child: None,
            rx,
            logs: Vec::new(),
            max_logs,
        }
    }

    /// Find the server binary.
    fn binary_path() -> Option<std::path::PathBuf> {
        let exe = std::env::current_exe().ok()?;
        let dir = exe.parent()?;

        // 1. Next to the app (plain name or release asset name)
        let candidates: &[&str] = if cfg!(windows) {
            &["s-pen-server.exe", "s-pen-server-windows.exe"]
        } else {
            &["s-pen-server", "s-pen-server-linux"]
        };
        for name in candidates {
            let candidate = dir.join(name);
            if candidate.exists() {
                return Some(candidate);
            }
        }

        // 2. Dev layout: ../server/target/{release,debug}/s-pen-server
        for profile in ["release", "debug"] {
            let dev = dir.join("../../server/target").join(profile).join(if cfg!(windows) {
                "s-pen-server.exe"
            } else {
                "s-pen-server"
            });
            if dev.exists() {
                return Some(dev);
            }
        }

        None
    }

    pub fn start(&mut self, port: u16, verbose: bool, extra_args: &[String]) -> Result<(), String> {
        if self.child.is_some() {
            return Ok(());
        }

        let bin = Self::binary_path().ok_or_else(|| {
            "s-pen-server binary not found (place it next to the app, or build server/target/release)"
                .to_string()
        })?;

        let mut cmd = Command::new(bin);
        cmd.arg("--port").arg(port.to_string());
        if verbose {
            cmd.arg("--verbose");
        }
        for arg in extra_args {
            cmd.arg(arg);
        }

        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|e| format!("Failed to spawn server: {e}"))?;

        let (tx, rx) = mpsc::channel::<String>();
        self.rx = rx;

        // Drain stdout
        if let Some(stdout) = child.stdout.take() {
            spawn_reader(stdout, tx.clone());
        }
        // Drain stderr
        if let Some(stderr) = child.stderr.take() {
            spawn_reader(stderr, tx);
        }

        self.child = Some(child);
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
            // Drain whatever is left in the channel
            self.drain();
        }
    }

    /// Poll for output; returns true if new lines arrived.
    pub fn drain(&mut self) -> bool {
        let mut got = false;
        loop {
            match self.rx.recv_timeout(std::time::Duration::ZERO) {
                Ok(line) => {
                    self.push_log(line);
                    got = true;
                }
                Err(RecvTimeoutError::Disconnected) | Err(RecvTimeoutError::Timeout) => break,
            }
        }
        got
    }

    fn push_log(&mut self, text: String) {
        self.logs.push(LogEntry {
            text,
        });
        if self.logs.len() > self.max_logs {
            let excess = self.logs.len() - self.max_logs;
            self.logs.drain(..excess);
        }
    }

    /// Move all buffered log lines out (app copies them into its own display vec).
    pub fn take_logs(&mut self) -> Vec<LogEntry> {
        std::mem::take(&mut self.logs)
    }

    /// True if the child is still alive (reaps zombies).
    pub fn poll(&mut self) -> bool {
        if let Some(child) = self.child.as_mut() {
            match child.try_wait() {
                Ok(Some(_status)) => {
                    self.child = None;
                    false
                }
                Ok(None) => true,
                Err(_) => {
                    self.child = None;
                    false
                }
            }
        } else {
            false
        }
    }

    pub fn state(&mut self) -> ServerState {
        if self.child.is_none() {
            return ServerState::Stopped;
        }
        if self.poll() {
            ServerState::Running
        } else {
            ServerState::Stopped
        }
    }
}

fn spawn_reader<R: Read + Send + 'static>(reader: R, tx: mpsc::Sender<String>) {
    std::thread::spawn(move || {
        let reader = BufReader::new(reader);
        for line in reader.lines() {
            match line {
                Ok(line) => {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
}
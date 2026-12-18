//! Launcher state (PIDs of the running services) and process control:
//! liveness, stopping a process with its children, single instance.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
#[cfg(unix)]
use std::time::Duration;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

/// Saved in `processes.json` while services run.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub backend_pid: Option<u32>,
    pub frontend_pid: Option<u32>,
    /// The PID leads a process group (inline mode on Unix): stop the group.
    pub backend_group: Option<bool>,
    pub frontend_group: Option<bool>,
    /// Shell running the service inside a separate Linux terminal.
    pub backend_shell_pid: Option<u32>,
    pub frontend_shell_pid: Option<u32>,
    /// Launcher running the containers (Docker mode).
    pub docker_launcher_pid: Option<u32>,
}

/// One managed service, as recorded in the state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Managed {
    pub pid: u32,
    pub group: bool,
    pub shell_pid: Option<u32>,
}

impl State {
    pub fn backend(&self) -> Option<Managed> {
        self.backend_pid.map(|pid| Managed {
            pid,
            group: self.backend_group.unwrap_or(false),
            shell_pid: self.backend_shell_pid,
        })
    }

    pub fn frontend(&self) -> Option<Managed> {
        self.frontend_pid.map(|pid| Managed {
            pid,
            group: self.frontend_group.unwrap_or(false),
            shell_pid: self.frontend_shell_pid,
        })
    }

    pub fn docker_launcher(&self) -> Option<Managed> {
        self.docker_launcher_pid.map(|pid| Managed {
            pid,
            group: false,
            shell_pid: None,
        })
    }

    /// All recorded PIDs (services, their shells, Docker launcher).
    pub fn pids(&self) -> Vec<u32> {
        [
            self.backend_pid,
            self.frontend_pid,
            self.backend_shell_pid,
            self.frontend_shell_pid,
            self.docker_launcher_pid,
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

pub fn save_state(path: &Path, state: &State) -> Result<()> {
    fs::write(path, serde_json::to_vec_pretty(state)?)?;
    Ok(())
}

/// Saved state; a missing or unreadable file is an empty state.
pub fn load_state(path: &Path) -> State {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Parses `tasklist /FO CSV /NH` output: does a line have this PID?
pub fn tasklist_has_pid(output: &str, pid: u32) -> bool {
    output.lines().any(|line| {
        let fields: Vec<&str> =
            line.trim().split("\",\"").map(|field| field.trim_matches('"')).collect();
        fields.get(1).and_then(|value| value.parse::<u32>().ok()) == Some(pid)
    })
}

pub fn pid_alive(pid: u32) -> bool {
    if cfg!(windows) {
        Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
            .stderr(Stdio::null())
            .output()
            .map(|output| tasklist_has_pid(&String::from_utf8_lossy(&output.stdout), pid))
            .unwrap_or(false)
    } else {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }
}

/// Refuses to start twice; a state left by a crashed launcher (no live PID)
/// is removed.
pub fn ensure_not_running(state_file: &Path) -> Result<()> {
    let state = load_state(state_file);
    if state.pids().is_empty() {
        return Ok(());
    }
    if state.pids().into_iter().any(pid_alive) {
        bail!("A launcher instance appears to be running. Run `bces-dev stop` first.");
    }
    println!(
        "[BCES] Removing the state of a previous launcher that did not stop cleanly."
    );
    let _ = fs::remove_file(state_file);
    Ok(())
}

#[cfg(unix)]
fn kill(signal: &str, target: &str) {
    let _ =
        Command::new("kill").args([signal, "--", target]).stderr(Stdio::null()).status();
}

/// Children of a process, deepest first (Linux and WSL, through `pgrep`).
#[cfg(unix)]
fn descendants(pid: u32) -> Vec<u32> {
    let mut result = Vec::new();
    if let Ok(output) = Command::new("pgrep").args(["-P", &pid.to_string()]).output() {
        for child in String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| line.trim().parse::<u32>().ok())
        {
            result.extend(descendants(child));
            result.push(child);
        }
    }
    result
}

/// Stops a process and all its children: politely first, then by force.
pub fn terminate(managed: Managed) {
    #[cfg(windows)]
    {
        for pid in managed.shell_pid.into_iter().chain([managed.pid]) {
            let _ = Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
    #[cfg(unix)]
    {
        let mut targets: Vec<String> = Vec::new();
        for root in managed.shell_pid.into_iter().chain([managed.pid]) {
            targets.extend(descendants(root).into_iter().map(|pid| pid.to_string()));
            targets.push(root.to_string());
        }
        if managed.group {
            targets.push(format!("-{}", managed.pid));
        }
        for target in &targets {
            kill("-TERM", target);
        }
        std::thread::sleep(Duration::from_millis(1500));
        for target in &targets {
            kill("-KILL", target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_round_trips_and_tolerates_old_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("processes.json");
        assert_eq!(load_state(&file), State::default());
        let state = State {
            backend_pid: Some(10),
            frontend_pid: Some(20),
            backend_shell_pid: Some(9),
            ..State::default()
        };
        save_state(&file, &state).unwrap();
        assert_eq!(load_state(&file), state);
        assert_eq!(state.pids(), vec![10, 20, 9]);
        assert_eq!(
            state.backend(),
            Some(Managed {
                pid: 10,
                group: false,
                shell_pid: Some(9)
            })
        );
        fs::write(&file, r#"{"backend_pid": 5}"#).unwrap();
        assert_eq!(load_state(&file).backend_pid, Some(5));
        fs::write(&file, "not json").unwrap();
        assert_eq!(load_state(&file), State::default());
    }

    #[test]
    fn tasklist_output_is_parsed() {
        let output = "\"node.exe\",\"1234\",\"Console\",\"1\",\"50 000 Ko\"\r\n";
        assert!(tasklist_has_pid(output, 1234));
        assert!(!tasklist_has_pid(output, 123));
        assert!(!tasklist_has_pid(
            "INFO: No tasks are running which match the specified criteria.",
            1234
        ));
    }

    #[test]
    fn the_current_process_is_alive_and_a_stale_state_is_cleared() {
        assert!(pid_alive(std::process::id()));
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("processes.json");
        ensure_not_running(&file).unwrap();
        save_state(
            &file,
            &State {
                backend_pid: Some(std::process::id()),
                ..State::default()
            },
        )
        .unwrap();
        assert!(
            ensure_not_running(&file).is_err(),
            "a live PID blocks a second launcher"
        );
        // PIDs are multiples of 4 on Windows and capped well below this on Linux.
        save_state(
            &file,
            &State {
                backend_pid: Some(4_194_303),
                ..State::default()
            },
        )
        .unwrap();
        ensure_not_running(&file).unwrap();
        assert!(!file.exists());
    }
}

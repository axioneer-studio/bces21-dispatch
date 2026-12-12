//! Where services run: each in its own terminal window (Windows PowerShell
//! consoles, Linux terminal emulators), or both in the launcher's terminal
//! with prefixed logs (macOS, WSL without a graphical session, `--inline`).

use std::path::PathBuf;
use std::process::Stdio;
#[cfg(target_os = "linux")]
use std::time::Duration;

use anyhow::{Context, Result};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

use crate::project::plain_path;
use crate::tools::CommandLine;

/// A service to start.
#[derive(Clone, Debug)]
pub struct ServiceSpec {
    /// `BACKEND` or `FRONTEND`: log prefix.
    pub label: &'static str,
    /// Window title.
    pub title: String,
    pub cwd: PathBuf,
    pub command: CommandLine,
    /// Lines shown before the service starts (URLs…).
    pub banner: Vec<String>,
    /// Written by the Linux terminal's shell with its PID.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub pid_file: PathBuf,
}

/// Separate windows, or the launcher's terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Windows,
    Inline,
}

/// A started service.
pub struct Running {
    pub child: Child,
    pub group: bool,
    pub shell_pid: Option<u32>,
}

/// Separate windows when the platform has them, unless `--inline`.
pub fn choose_layout(inline: bool) -> Layout {
    if inline {
        return Layout::Inline;
    }
    if cfg!(windows) {
        return Layout::Windows;
    }
    #[cfg(target_os = "linux")]
    {
        let graphical = std::env::var_os("DISPLAY").is_some()
            || std::env::var_os("WAYLAND_DISPLAY").is_some();
        if graphical && linux::find_terminal().is_some() {
            return Layout::Windows;
        }
    }
    Layout::Inline
}

/// PowerShell single-quoted string.
pub fn ps_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// POSIX shell single-quoted string.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// Script of a Windows console: runs the service, then keeps the window open
/// with its exit code so errors stay readable.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn powershell_script(spec: &ServiceSpec) -> String {
    let command = std::iter::once(&spec.command.program)
        .chain(&spec.command.args)
        .map(|part| ps_quote(part))
        .collect::<Vec<_>>();
    let banner: String = spec
        .banner
        .iter()
        .map(|line| format!("Write-Host {} -ForegroundColor Cyan; ", ps_quote(line)))
        .collect();
    format!(
        "$Host.UI.RawUI.WindowTitle = {title}; Set-Location -LiteralPath {cwd}; {banner}& {command}; \
         $exitCode = $LASTEXITCODE; if ($null -eq $exitCode) {{ $exitCode = 0 }}; Write-Host ''; \
         if ($exitCode -eq 0) {{ Write-Host '[BCES] {label} stopped normally.' -ForegroundColor Yellow }} \
         else {{ Write-Host ('[BCES] {label} stopped with exit code ' + $exitCode) -ForegroundColor Red }}; \
         Write-Host '[BCES] This PowerShell window remains open for debugging.' -ForegroundColor Yellow",
        title = ps_quote(&spec.title),
        cwd = ps_quote(&plain_path(&spec.cwd).to_string_lossy()),
        command = command.join(" "),
        label = spec.label,
    )
}

/// Script of a Linux terminal: records the shell's PID, runs the service and
/// waits for Enter so errors stay readable.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn bash_script(spec: &ServiceSpec) -> String {
    let command = std::iter::once(&spec.command.program)
        .chain(&spec.command.args)
        .map(|part| shell_quote(part))
        .collect::<Vec<_>>();
    let banner: String =
        spec.banner.iter().map(|line| format!("echo {}; ", shell_quote(line))).collect();
    format!(
        "echo $$ > {pid_file}; cd -- {cwd} || {{ echo 'Could not enter project directory'; read -r _; exit 1; }}; \
         printf '\\033]0;%s\\007' {title}; {banner}{command}; code=$?; echo; \
         echo \"[BCES] {label} stopped with exit code $code\"; echo '[BCES] Press Enter to close this terminal.'; read -r _; exit $code",
        pid_file = shell_quote(&spec.pid_file.to_string_lossy()),
        cwd = shell_quote(&spec.cwd.to_string_lossy()),
        title = shell_quote(&spec.title),
        command = command.join(" "),
        label = spec.label,
    )
}

/// Starts the service in the chosen layout.
pub async fn spawn(spec: &ServiceSpec, layout: Layout) -> Result<Running> {
    match layout {
        Layout::Inline => spawn_inline(spec),
        Layout::Windows => spawn_window(spec).await,
    }
}

fn spawn_inline(spec: &ServiceSpec) -> Result<Running> {
    for line in &spec.banner {
        println!("[{}] {line}", spec.label);
    }
    let mut command = Command::new(&spec.command.program);
    command
        .args(&spec.command.args)
        .current_dir(plain_path(&spec.cwd))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    command.process_group(0);
    let child = command
        .spawn()
        .with_context(|| format!("Could not start `{}`", spec.command.display()))?;
    Ok(Running {
        child,
        group: cfg!(unix),
        shell_pid: None,
    })
}

#[cfg(windows)]
async fn spawn_window(spec: &ServiceSpec) -> Result<Running> {
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    let mut command = Command::new("powershell.exe");
    command.args([
        "-NoLogo",
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-NoExit",
        "-Command",
        &powershell_script(spec),
    ]);
    command.creation_flags(CREATE_NEW_CONSOLE);
    let child = command.spawn().context("Could not open a PowerShell console")?;
    Ok(Running {
        child,
        group: false,
        shell_pid: None,
    })
}

#[cfg(target_os = "linux")]
async fn spawn_window(spec: &ServiceSpec) -> Result<Running> {
    let _ = std::fs::remove_file(&spec.pid_file);
    let terminal = linux::find_terminal().context(
        "No supported terminal emulator found. Install GNOME Terminal, Konsole, XFCE Terminal, XTerm or another supported terminal, or use --inline.",
    )?;
    let mut command = Command::new(&terminal);
    command.args(linux::terminal_args(&terminal, &spec.title, &bash_script(spec)));
    let child = command.spawn().with_context(|| {
        format!("Could not start terminal emulator {}", terminal.display())
    })?;
    let shell_pid = read_pid_file(&spec.pid_file).await;
    Ok(Running {
        child,
        group: false,
        shell_pid,
    })
}

#[cfg(all(unix, not(target_os = "linux")))]
async fn spawn_window(spec: &ServiceSpec) -> Result<Running> {
    spawn_inline(spec)
}

#[cfg(target_os = "linux")]
async fn read_pid_file(path: &std::path::Path) -> Option<u32> {
    for _ in 0..60 {
        if let Some(pid) =
            std::fs::read_to_string(path).ok().and_then(|text| text.trim().parse().ok())
        {
            return Some(pid);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    None
}

#[cfg(target_os = "linux")]
pub mod linux {
    //! Terminal emulators and their command-line syntax.

    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::shell_quote;

    const TERMINALS: [&str; 12] = [
        "gnome-terminal",
        "kgx",
        "konsole",
        "xfce4-terminal",
        "mate-terminal",
        "lxterminal",
        "kitty",
        "alacritty",
        "foot",
        "xterm",
        "terminator",
        "x-terminal-emulator",
    ];

    /// `$TERMINAL` first, then the usual emulators.
    pub fn find_terminal() -> Option<PathBuf> {
        let preferred =
            std::env::var("TERMINAL").ok().filter(|value| !value.trim().is_empty());
        preferred
            .into_iter()
            .chain(TERMINALS.iter().map(|name| (*name).to_owned()))
            .find_map(|candidate| {
                let output = Command::new("sh")
                    .args(["-c", &format!("command -v {}", shell_quote(&candidate))])
                    .output()
                    .ok()?;
                let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                (output.status.success() && !path.is_empty()).then(|| PathBuf::from(path))
            })
    }

    pub fn terminal_args(terminal: &Path, title: &str, script: &str) -> Vec<String> {
        let name = terminal.file_name().and_then(std::ffi::OsStr::to_str).unwrap_or("");
        let bash = ["bash", "-lc", script];
        let mut args: Vec<&str> = match name {
            "gnome-terminal" => vec!["--wait", "--title", title, "--"],
            "kgx" => vec!["--title", title, "--"],
            "terminator" => vec!["-T", title, "-x"],
            "konsole" => vec!["--separate", "--nofork", "--title", title, "-e"],
            "mate-terminal" => vec!["--disable-factory", "--title", title, "--"],
            "lxterminal" => vec!["--no-remote", "--title", title, "-e"],
            "kitty" | "foot" => vec!["--title", title],
            "alacritty" => vec!["--title", title, "-e"],
            "xfce4-terminal" => {
                let command = format!("bash -lc {}", shell_quote(script));
                return ["--disable-server", "--title", title, "--command", &command]
                    .iter()
                    .map(|s| (*s).to_owned())
                    .collect();
            }
            // xterm and x-terminal-emulator syntax.
            _ => vec!["-T", title, "-e"],
        };
        args.extend(bash);
        args.into_iter().map(str::to_owned).collect()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn terminals_receive_their_own_syntax() {
            let args =
                terminal_args(Path::new("/usr/bin/gnome-terminal"), "BCES", "echo");
            assert_eq!(
                args,
                vec!["--wait", "--title", "BCES", "--", "bash", "-lc", "echo"]
            );
            let args = terminal_args(Path::new("/usr/bin/xterm"), "BCES", "echo");
            assert_eq!(args, vec!["-T", "BCES", "-e", "bash", "-lc", "echo"]);
            let args =
                terminal_args(Path::new("/usr/bin/xfce4-terminal"), "BCES", "echo");
            assert_eq!(args.last().unwrap(), "bash -lc 'echo'");
        }
    }
}

/// Copies a service's output to the launcher's terminal, line by line, with
/// its label (inline layout; nothing to copy for a separate window).
pub fn pipe_logs(child: &mut Child, label: &'static str) -> tokio::task::JoinHandle<()> {
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let out = async move {
        if let Some(stdout) = stdout {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                println!("[{label}] {line}");
            }
        }
    };
    let err = async move {
        if let Some(stderr) = stderr {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                eprintln!("[{label}] {line}");
            }
        }
    };
    tokio::spawn(async move {
        tokio::join!(out, err);
    })
}

/// The port is free on this machine.
pub fn port_free(port: u16) -> bool {
    std::net::TcpListener::bind(("127.0.0.1", port)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> ServiceSpec {
        ServiceSpec {
            label: "BACKEND",
            title: "BCES Dispatch - Backend".into(),
            cwd: PathBuf::from("/work/it's/backend"),
            command: CommandLine::new("cargo", &["watch", "-x", "run"]),
            banner: vec!["[BCES] API: http://localhost:8000".into()],
            pid_file: PathBuf::from("/tmp/backend.pid"),
        }
    }

    #[test]
    fn quoting_escapes_single_quotes() {
        assert_eq!(ps_quote("it's"), "'it''s'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
    }

    #[test]
    fn powershell_scripts_run_the_command_and_keep_the_window_open() {
        let script = powershell_script(&spec());
        assert!(script.contains("& 'cargo' 'watch' '-x' 'run'"));
        assert!(script.contains("it''s"));
        assert!(script.contains("remains open"));
        assert!(script.contains("http://localhost:8000"));
    }

    #[test]
    fn bash_scripts_record_their_pid_and_wait() {
        let script = bash_script(&spec());
        assert!(script.starts_with("echo $$ > '/tmp/backend.pid'"));
        assert!(script.contains("'cargo' 'watch' '-x' 'run'"));
        assert!(script.contains("read -r _; exit $code"));
    }

    #[test]
    fn inline_layout_can_be_forced() {
        assert_eq!(choose_layout(true), Layout::Inline);
        if cfg!(windows) {
            assert_eq!(choose_layout(false), Layout::Windows);
        }
    }

    #[test]
    fn busy_ports_are_detected() {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(!port_free(port));
        drop(listener);
        // Linux (CI) ne rend pas toujours le port à l'instant où l'écoute se ferme :
        // on laisse jusqu'à 2 s avant de conclure qu'il reste pris.
        let freed = (0..100).any(|_| {
            port_free(port) || {
                std::thread::sleep(std::time::Duration::from_millis(20));
                false
            }
        });
        assert!(freed, "le port {port} est resté pris après la fermeture");
    }
}

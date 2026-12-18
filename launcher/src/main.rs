//! `bces-dev` : lance l'environnement de développement de BCES Dispatch
//! (backend Rust avec `cargo watch`, frontend Nuxt), l'arrête et affiche son
//! état, sous Windows, Linux et WSL2, sur la machine ou dans Docker.

mod backend;
mod docker;
mod frontend;
mod process;
mod project;
mod terminal;
mod tools;

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand};

use crate::backend::{BackendMode, prepare_backend};
use crate::docker::{Target, ask_target};
use crate::frontend::{dev_command, prepare_frontend};
use crate::process::{
    State, ensure_not_running, load_state, pid_alive, save_state, terminate,
};
use crate::project::{ProjectPaths, resolve_root};
use crate::terminal::{
    Layout, Running, ServiceSpec, choose_layout, pipe_logs, port_free, spawn,
};

const BACKEND_URL: &str = "http://localhost:8000";
const DOCS_URL: &str = "http://localhost:8000/docs";
const FRONTEND_URL: &str = "http://localhost:3000";

#[derive(Parser, Debug)]
#[command(name = "bces-dev", version, about = "BCES Dispatch development launcher")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Project root (defaults to the repository containing the current directory)
    #[arg(long, global = true)]
    root: Option<PathBuf>,
}

#[derive(Subcommand, Debug, PartialEq, Eq)]
enum Commands {
    /// Prepare dependencies and start backend + frontend (default)
    Start(StartOptions),
    /// Stop the processes started by this launcher
    Stop,
    /// Display launcher process status
    Status,
}

/// Without these options, `start` asks where to run.
#[derive(Args, Clone, Copy, Debug, Default, PartialEq, Eq)]
struct StartOptions {
    /// Run in Docker
    #[arg(long, conflicts_with_all = ["no_docker", "no_watch", "inline"])]
    docker: bool,
    /// Run on this machine, without Docker
    #[arg(long)]
    no_docker: bool,
    /// Docker: with local PostgreSQL and RustFS containers
    #[arg(long, requires = "docker", conflicts_with_all = ["no_local", "no_docker", "no_watch", "inline"])]
    local: bool,
    /// Docker: with the database and S3 of launcher/docker/.env
    #[arg(long, requires = "docker", conflicts_with_all = ["no_docker", "no_watch", "inline"])]
    no_local: bool,
    /// Without Docker: run the compiled backend binary instead of `cargo watch -x run`
    #[arg(long)]
    no_watch: bool,
    /// Without Docker: run both services in this terminal with prefixed logs
    #[arg(long)]
    inline: bool,
}

impl StartOptions {
    /// Answer to « in Docker? », when the options give it.
    fn docker_choice(self) -> Option<bool> {
        if self.docker {
            Some(true)
        } else {
            (self.no_docker || self.no_watch || self.inline).then_some(false)
        }
    }

    /// Answer to « local PostgreSQL and RustFS? », when the options give it.
    fn local_choice(self) -> Option<bool> {
        (self.local || self.no_local).then_some(self.local)
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let root = resolve_root(cli.root.as_deref(), &std::env::current_dir()?)?;
    let paths = ProjectPaths::in_user_cache(root)?;
    match cli.command.unwrap_or(Commands::Start(StartOptions::default())) {
        Commands::Start(options) => {
            let target = ask_target(options.docker_choice(), options.local_choice())?;
            // After the questions: another launcher may have started meanwhile.
            ensure_not_running(&paths.state)?;
            match target {
                Target::Docker {
                    local,
                } => {
                    let state = State {
                        docker_launcher_pid: Some(std::process::id()),
                        ..State::default()
                    };
                    // Two launchers would remove each other's containers.
                    save_state(&paths.state, &state)?;
                    let result = docker::start(&paths, local).await;
                    clean_state(&paths);
                    result
                }
                Target::Native => start(&paths, options.no_watch, options.inline).await,
            }
        }
        Commands::Stop => stop(&paths),
        Commands::Status => {
            status(&paths);
            Ok(())
        }
    }
}

fn backend_spec(paths: &ProjectPaths, mode: &BackendMode) -> ServiceSpec {
    ServiceSpec {
        label: "BACKEND",
        title: "BCES Dispatch - Backend".into(),
        cwd: paths.backend.clone(),
        command: mode.command(),
        banner: vec![
            format!("[BCES] Starting the Rust backend: {}", mode.description()),
            format!("[BCES] API    : {BACKEND_URL}"),
            format!("[BCES] Swagger: {DOCS_URL}"),
        ],
        pid_file: paths.backend_pid_file.clone(),
    }
}

fn frontend_spec(paths: &ProjectPaths) -> ServiceSpec {
    ServiceSpec {
        label: "FRONTEND",
        title: "BCES Dispatch - Frontend".into(),
        cwd: paths.frontend.clone(),
        command: dev_command(),
        banner: vec![
            "[BCES] Starting Nuxt...".into(),
            format!("[BCES] Frontend: {FRONTEND_URL}"),
        ],
        pid_file: paths.frontend_pid_file.clone(),
    }
}

fn check_ports() -> Result<()> {
    for (port, service) in [(8000, "backend"), (3000, "frontend")] {
        if !port_free(port) {
            bail!(
                "Port {port} ({service}) is already in use. Stop the process using it (or run `bces-dev stop` if a previous launcher left it running)."
            );
        }
    }
    Ok(())
}

fn stop_running(running: &mut Running) {
    if let Some(pid) = running.child.id() {
        terminate(process::Managed {
            pid,
            group: running.group,
            shell_pid: running.shell_pid,
        });
    }
}

fn clean_state(paths: &ProjectPaths) {
    let _ = fs::remove_file(&paths.state);
    let _ = fs::remove_file(&paths.backend_pid_file);
    let _ = fs::remove_file(&paths.frontend_pid_file);
}

async fn start(paths: &ProjectPaths, no_watch: bool, inline: bool) -> Result<()> {
    check_ports()?;
    let mode = prepare_backend(paths, no_watch)?;
    prepare_frontend(paths)?;
    let layout = choose_layout(inline);

    println!("[BCES] Starting BCES Dispatch development environment");
    println!("[BCES] Project : {}", project::plain_path(&paths.root).display());
    println!("[BCES] Backend : {BACKEND_URL}");
    println!("[BCES] Swagger : {DOCS_URL}");
    println!("[BCES] Frontend: {FRONTEND_URL}");
    match layout {
        Layout::Windows => {
            println!(
                "[BCES] Backend and frontend are running in separate terminal windows."
            );
            println!("[BCES] Stop them with Ctrl+C here or `bces-dev stop`.\n");
        }
        Layout::Inline => {
            println!("[BCES] Logs are prefixed with [BACKEND] and [FRONTEND].");
            println!("[BCES] Press Ctrl+C to stop both services.\n");
        }
    }

    let mut backend = spawn(&backend_spec(paths, &mode), layout)
        .await
        .context("Could not start the backend")?;
    let mut frontend = match spawn(&frontend_spec(paths), layout).await {
        Ok(running) => running,
        Err(error) => {
            stop_running(&mut backend);
            let _ = backend.child.wait().await;
            clean_state(paths);
            return Err(error.context("Could not start the frontend"));
        }
    };

    let state = State {
        backend_pid: backend.child.id(),
        frontend_pid: frontend.child.id(),
        backend_group: Some(backend.group),
        frontend_group: Some(frontend.group),
        backend_shell_pid: backend.shell_pid,
        frontend_shell_pid: frontend.shell_pid,
        docker_launcher_pid: None,
    };
    if let Err(error) = save_state(&paths.state, &state) {
        eprintln!(
            "[BCES] Could not save the launcher state ({error}); `bces-dev stop` will not find these services."
        );
    }

    let backend_logs = pipe_logs(&mut backend.child, "BACKEND");
    let frontend_logs = pipe_logs(&mut frontend.child, "FRONTEND");

    // A service that stops (crash, compilation failure, window closed) stops
    // the other one too: never leave half the environment running.
    let outcome = tokio::select! {
        result = backend.child.wait() => {
            println!("\n[BCES] Backend stopped: {}", describe(result));
            "backend stopped"
        }
        result = frontend.child.wait() => {
            println!("\n[BCES] Frontend stopped: {}", describe(result));
            "frontend stopped"
        }
        signal = tokio::signal::ctrl_c() => {
            signal.context("Failed to listen for Ctrl+C")?;
            println!("\n[BCES] Ctrl+C received.");
            "Ctrl+C"
        }
    };

    stop_running(&mut frontend);
    stop_running(&mut backend);
    let _ = tokio::join!(
        backend.child.wait(),
        frontend.child.wait(),
        backend_logs,
        frontend_logs
    );
    clean_state(paths);
    println!("[BCES] Both services stopped ({outcome}).");
    Ok(())
}

fn describe(result: std::io::Result<std::process::ExitStatus>) -> String {
    match result {
        Ok(status) if status.success() => "exited normally".into(),
        Ok(status) => format!("exited with {status}"),
        Err(error) => format!("unknown status ({error})"),
    }
}

fn stop(paths: &ProjectPaths) -> Result<()> {
    let state = load_state(&paths.state);
    let mut found = false;
    for (name, managed) in [("frontend", state.frontend()), ("backend", state.backend())]
    {
        if let Some(managed) = managed {
            found = true;
            println!("[BCES] Stopping {name} (PID {})...", managed.pid);
            terminate(managed);
        }
    }
    if let Some(managed) = state.docker_launcher().filter(|m| pid_alive(m.pid)) {
        found = true;
        println!("[BCES] Stopping the Docker launcher (PID {})...", managed.pid);
        terminate(managed);
    }
    clean_state(paths);
    if found {
        println!("[BCES] Stop signal sent.");
    }
    if !docker::running_services(paths).is_empty() {
        found = true;
        println!("[BCES] Stopping the Docker containers...");
        docker::down(paths)?;
    }
    if !found {
        println!("[BCES] No launcher-managed processes found.");
    }
    Ok(())
}

fn status_line(name: &str, pid: Option<u32>, url: &str) -> String {
    match pid {
        Some(pid) if pid_alive(pid) => format!("[RUNNING] {name} (PID {pid}) - {url}"),
        Some(pid) => format!("[STOPPED] {name} (stale PID {pid})"),
        None => format!("[STOPPED] {name}"),
    }
}

fn status(paths: &ProjectPaths) {
    let containers = docker::running_services(paths);
    if !containers.is_empty() {
        println!("[RUNNING] Docker containers: {}", containers.join(", "));
        println!("[BCES] Backend : {BACKEND_URL}");
        println!("[BCES] Frontend: {FRONTEND_URL}");
        return;
    }
    let state = load_state(&paths.state);
    println!("{}", status_line("Backend", state.backend_pid, BACKEND_URL));
    println!("{}", status_line("Frontend", state.frontend_pid, FRONTEND_URL));
    for (port, name) in [(8000, "Backend"), (3000, "Frontend")] {
        let managed = if name == "Backend" {
            state.backend_pid
        } else {
            state.frontend_pid
        };
        if managed.is_none() && !port_free(port) {
            println!(
                "[WARNING] Port {port} is in use by a process this launcher did not start."
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Cli {
        Cli::try_parse_from(std::iter::once("bces-dev").chain(args.iter().copied()))
            .unwrap()
    }

    #[test]
    fn start_is_the_default_command() {
        let cli = parse(&[]);
        assert_eq!(cli.command, None);
        assert_eq!(
            parse(&["start"]).command,
            Some(Commands::Start(StartOptions::default()))
        );
        assert_eq!(
            parse(&["start", "--no-watch", "--inline"]).command,
            Some(Commands::Start(StartOptions {
                no_watch: true,
                inline: true,
                ..StartOptions::default()
            }))
        );
        assert_eq!(parse(&["stop"]).command, Some(Commands::Stop));
        assert_eq!(parse(&["status"]).command, Some(Commands::Status));
    }

    fn choices(args: &[&str]) -> (Option<bool>, Option<bool>) {
        match parse(args).command {
            Some(Commands::Start(options)) => {
                (options.docker_choice(), options.local_choice())
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn options_answer_the_docker_questions() {
        assert_eq!(choices(&["start"]), (None, None));
        assert_eq!(choices(&["start", "--docker"]), (Some(true), None));
        assert_eq!(choices(&["start", "--docker", "--local"]), (Some(true), Some(true)));
        assert_eq!(
            choices(&["start", "--docker", "--no-local"]),
            (Some(true), Some(false))
        );
        assert_eq!(choices(&["start", "--no-docker"]), (Some(false), None));
        assert_eq!(choices(&["start", "--inline"]), (Some(false), None));
        for args in [
            ["bces-dev", "start", "--docker", "--inline"],
            ["bces-dev", "start", "--no-docker", "--local"],
        ] {
            assert!(Cli::try_parse_from(args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn root_is_a_global_option() {
        assert_eq!(
            parse(&["--root", "/path/to/bces21-dispatch", "start"]).root,
            Some(PathBuf::from("/path/to/bces21-dispatch"))
        );
        assert_eq!(
            parse(&["status", "--root", "repo"]).root,
            Some(PathBuf::from("repo"))
        );
        assert!(Cli::try_parse_from(["bces-dev", "launch"]).is_err());
    }

    #[test]
    fn specs_show_the_local_urls() {
        let paths = ProjectPaths::new(
            PathBuf::from("/work/bces"),
            std::path::Path::new("/cache"),
        );
        let backend = backend_spec(&paths, &BackendMode::Watch);
        assert_eq!(backend.command.display(), "cargo watch -x run");
        assert!(backend.banner.iter().any(|line| line.contains(DOCS_URL)));
        assert_eq!(backend.cwd, paths.backend);
        let frontend = frontend_spec(&paths);
        assert!(frontend.banner.iter().any(|line| line.contains(FRONTEND_URL)));
        assert_eq!(frontend.cwd, paths.frontend);
    }

    #[test]
    fn status_lines_report_stale_pids() {
        assert!(status_line("Backend", None, BACKEND_URL).starts_with("[STOPPED]"));
        assert!(
            status_line("Backend", Some(std::process::id()), BACKEND_URL)
                .starts_with("[RUNNING]")
        );
    }
}

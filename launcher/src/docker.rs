//! Docker mode: the backend and the frontend run in containers
//! (`launcher/docker/`), with PostgreSQL and RustFS on request.

use std::fs;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::project::ProjectPaths;
use crate::tools::{CommandLine, run_visible, tool_available};

/// Compose project: prefix of the containers and volumes.
const PROJECT: &str = "bces-dispatch-dev";
const DEV_FILE: &str = "docker-compose.dev.yml";
const LOCAL_FILE: &str = "docker-compose.local.yml";

/// Where the development environment runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Cargo and Node.js of this machine.
    Native,
    /// Containers; `local`: with PostgreSQL and RustFS.
    Docker {
        local: bool,
    },
}

/// Yes/no answer, in English or French.
fn parse_answer(answer: &str) -> Option<bool> {
    match answer.trim().to_lowercase().as_str() {
        "y" | "yes" | "o" | "oui" => Some(true),
        "n" | "no" | "non" => Some(false),
        _ => None,
    }
}

/// Asks until the answer is clear.
fn ask(question: &str, input: &mut impl BufRead) -> Result<bool> {
    loop {
        print!("{question} [y/n] ");
        std::io::stdout().flush()?;
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            bail!("No answer to \"{question}\"");
        }
        if let Some(answer) = parse_answer(&line) {
            return Ok(answer);
        }
    }
}

/// Target from the options, asking for what they leave open. Without a terminal
/// to ask in, the answer to each question is no.
fn choose_target(
    docker: Option<bool>,
    local: Option<bool>,
    interactive: bool,
    input: &mut impl BufRead,
) -> Result<Target> {
    let mut answer = |given: Option<bool>, question: &str| match given {
        Some(value) => Ok(value),
        None if interactive => ask(question, input),
        None => Ok(false),
    };
    if !answer(docker, "Lancer en Docker ?")? {
        return Ok(Target::Native);
    }
    let local = answer(local, "Lancer PostgreSQL et RustFS en local ?")?;
    Ok(Target::Docker {
        local,
    })
}

/// `choose_target` with the launcher's terminal.
pub fn ask_target(docker: Option<bool>, local: Option<bool>) -> Result<Target> {
    let stdin = std::io::stdin();
    let interactive = stdin.is_terminal();
    choose_target(docker, local, interactive, &mut stdin.lock())
}

fn docker_dir(paths: &ProjectPaths) -> PathBuf {
    paths.root.join("launcher").join("docker")
}

/// `docker compose` with the files of the chosen mode.
fn compose(local: bool, args: &[&str]) -> CommandLine {
    let mut all = vec!["compose", "-p", PROJECT, "-f", DEV_FILE];
    if local {
        all.extend(["-f", LOCAL_FILE]);
    }
    all.extend(args);
    CommandLine::new("docker", &all)
}

/// `docker compose` on the existing containers, whatever their mode.
fn compose_project(args: &[&str]) -> CommandLine {
    let mut all = vec!["compose", "-p", PROJECT];
    all.extend(args);
    CommandLine::new("docker", &all)
}

/// Running services of this project; none without Docker.
pub fn running_services(paths: &ProjectPaths) -> Vec<String> {
    compose_project(&["ps", "--services", "--status", "running"])
        .to_command(&paths.state_dir())
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(|line| line.trim().to_owned())
                .filter(|line| !line.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Removes the containers; the volumes (database, files, builds) are kept.
pub fn down(paths: &ProjectPaths) -> Result<()> {
    run_visible(&compose_project(&["down", "--remove-orphans"]), &paths.state_dir())
}

fn check_docker(dir: &Path) -> Result<()> {
    if !tool_available(&CommandLine::new("docker", &["compose", "version"]), dir) {
        bail!(
            "Docker Compose is not available. Install Docker Desktop (or Docker Engine with the compose plugin), then run bces-dev again."
        );
    }
    if !tool_available(&CommandLine::new("docker", &["info"]), dir) {
        bail!(
            "The Docker engine is not running. Start Docker Desktop, wait until it is ready, then run bces-dev again."
        );
    }
    Ok(())
}

/// Creates `launcher/docker/.env` from `.env.example` on first run.
fn ensure_env_file(dir: &Path) -> Result<()> {
    let env = dir.join(".env");
    if !env.exists() {
        fs::copy(dir.join(".env.example"), &env)
            .with_context(|| format!("Cannot create {}", env.display()))?;
        println!(
            "[BCES] Created launcher/docker/.env from .env.example. Check your credentials."
        );
    }
    Ok(())
}

/// The response starts with a 2xx or 3xx HTTP status.
fn is_success(response: &[u8]) -> bool {
    response.starts_with(b"HTTP/1.")
        && matches!(response.get(8..10), Some([b' ', b'2' | b'3']))
}

async fn responds(port: u16, path: &str) -> bool {
    let request = async {
        let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port)).await?;
        let head = format!(
            "GET {path} HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(head.as_bytes()).await?;
        let mut status = [0; 12];
        stream.read_exact(&mut status).await?;
        std::io::Result::Ok(is_success(&status))
    };
    tokio::time::timeout(Duration::from_secs(10), request)
        .await
        .is_ok_and(|result| result.unwrap_or(false))
}

/// Says when a service answers (the first build takes several minutes).
async fn announce(name: &str, port: u16, path: &str, url: &str) {
    while !responds(port, path).await {
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    println!("\n[BCES] {name} ready: {url}\n");
}

/// Builds and starts the containers (the frontend once the backend answers),
/// shows their logs, and removes them on Ctrl+C or when they stop.
pub async fn start(paths: &ProjectPaths, local: bool) -> Result<()> {
    let dir = docker_dir(paths);
    check_docker(&dir)?;
    ensure_env_file(&dir)?;
    // Containers left running are updated in place: their ports are ours.
    if running_services(paths).is_empty() {
        crate::check_ports()?;
    }

    println!("[BCES] Starting BCES Dispatch in Docker");
    if local {
        println!("[BCES] Database and S3: local containers (those of .env are ignored)");
    } else {
        println!("[BCES] Database and S3: those of launcher/docker/.env");
    }
    println!("[BCES] Backend : {}", crate::BACKEND_URL);
    println!("[BCES] Swagger : {}", crate::DOCS_URL);
    println!("[BCES] Frontend: {}", crate::FRONTEND_URL);
    if local {
        println!(
            "[BCES] Postgres: postgres://postgres:postgres@localhost:5432/bces_dispatch"
        );
        println!("[BCES] RustFS  : http://localhost:9001 (bcesdev / bcesdevsecret)");
    }
    println!("[BCES] The first start compiles the backend: allow several minutes.");
    println!("[BCES] Press Ctrl+C to stop the containers (data is kept).\n");

    // Attached: the backend logs show while the frontend waits for it.
    let up = compose(
        local,
        &[
            "up",
            "--build",
            "--remove-orphans",
            "--attach",
            "backend",
            "--attach",
            "frontend",
        ],
    );
    let mut up = tokio::process::Command::from(up.to_command(&dir))
        .stdin(Stdio::null())
        .spawn()
        .context("Could not run docker compose")?;
    let ready = async {
        announce("Backend", 8000, "/health", crate::BACKEND_URL).await;
        announce("Frontend", 3000, "/", crate::FRONTEND_URL).await;
        std::future::pending::<()>().await;
    };
    let mut status = None;
    tokio::select! {
        result = up.wait() => status = Some(result?),
        signal = tokio::signal::ctrl_c() => {
            signal.context("Failed to listen for Ctrl+C")?;
        }
        () = ready => {}
    }
    if status.is_none() {
        // Ctrl+C also reached Compose, which stops the containers itself.
        if tokio::time::timeout(Duration::from_secs(20), up.wait()).await.is_err() {
            let _ = up.kill().await;
        }
    }
    println!("\n[BCES] Removing the containers (data is kept)...");
    down(paths)?;
    match status {
        // 130: Compose saw Ctrl+C before the launcher.
        Some(status) if !status.success() && status.code() != Some(130) => {
            bail!("docker compose stopped ({status}). See the messages above.")
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choose(
        docker: Option<bool>,
        local: Option<bool>,
        interactive: bool,
        typed: &str,
    ) -> Result<Target> {
        choose_target(docker, local, interactive, &mut typed.as_bytes())
    }

    #[test]
    fn questions_lead_to_the_three_modes() {
        assert_eq!(choose(None, None, true, "n\n").unwrap(), Target::Native);
        assert_eq!(
            choose(None, None, true, "y\r\ny\r\n").unwrap(),
            Target::Docker {
                local: true
            }
        );
        assert_eq!(
            choose(None, None, true, "oui\nnon\n").unwrap(),
            Target::Docker {
                local: false
            }
        );
    }

    #[test]
    fn unclear_answers_are_asked_again() {
        assert_eq!(choose(None, None, true, "\nmaybe\nN\n").unwrap(), Target::Native);
        assert!(choose(None, None, true, "").is_err(), "end of input");
    }

    #[test]
    fn options_and_scripts_skip_the_questions() {
        assert_eq!(choose(None, None, false, "").unwrap(), Target::Native);
        assert_eq!(
            choose(Some(true), Some(true), true, "").unwrap(),
            Target::Docker {
                local: true
            }
        );
        assert_eq!(
            choose(Some(true), None, true, "n\n").unwrap(),
            Target::Docker {
                local: false
            }
        );
    }

    #[test]
    fn the_local_file_is_added_on_request() {
        assert_eq!(
            compose(false, &["up"]).display(),
            "docker compose -p bces-dispatch-dev -f docker-compose.dev.yml up"
        );
        assert_eq!(
            compose(true, &["up"]).display(),
            "docker compose -p bces-dispatch-dev -f docker-compose.dev.yml -f docker-compose.local.yml up"
        );
    }

    #[test]
    fn compose_files_and_env_example_are_in_the_repository() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("docker");
        for file in [DEV_FILE, LOCAL_FILE, "backend.Dockerfile", ".env.example"] {
            assert!(dir.join(file).is_file(), "{file}");
        }
    }

    #[test]
    fn env_file_is_created_once() {
        let dir = tempfile::tempdir().unwrap();
        assert!(ensure_env_file(dir.path()).is_err());
        fs::write(dir.path().join(".env.example"), "A=1").unwrap();
        ensure_env_file(dir.path()).unwrap();
        fs::write(dir.path().join(".env"), "A=2").unwrap();
        ensure_env_file(dir.path()).unwrap();
        assert_eq!(fs::read_to_string(dir.path().join(".env")).unwrap(), "A=2");
    }

    #[test]
    fn only_successful_responses_are_ready() {
        assert!(is_success(b"HTTP/1.1 200"));
        assert!(is_success(b"HTTP/1.1 302"));
        assert!(!is_success(b"HTTP/1.1 503"));
        assert!(!is_success(b""));
    }
}

//! Rust backend (`backend/`): Cargo checks, build when dependencies change,
//! and the command that runs it (`cargo watch -x run` in development).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::project::{ProjectPaths, fingerprint, fingerprint_changed};
use crate::tools::{CommandLine, run_visible, tool_available};

/// Binary built by `cargo build` (see `[[bin]]` in `backend/Cargo.toml`).
pub const BINARY_NAME: &str = "bces-dispatch-api";

/// How the backend runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackendMode {
    /// `cargo watch -x run`: rebuilt and restarted on every change.
    Watch,
    /// `cargo run`: cargo-watch is not installed, no automatic reload.
    Run,
    /// The compiled debug binary, without Cargo (`--no-watch`).
    Binary(PathBuf),
}

impl BackendMode {
    pub fn command(&self) -> CommandLine {
        match self {
            Self::Watch => CommandLine::new("cargo", &["watch", "-x", "run"]),
            Self::Run => CommandLine::new("cargo", &["run"]),
            Self::Binary(path) => CommandLine {
                program: path.to_string_lossy().into_owned(),
                args: Vec::new(),
            },
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Self::Watch => "cargo watch (automatic reload)",
            Self::Run => "cargo run (no automatic reload)",
            Self::Binary(_) => "compiled binary (no automatic reload)",
        }
    }
}

/// Debug binary path for this platform.
pub fn debug_binary(backend: &Path) -> PathBuf {
    let name = if cfg!(windows) {
        format!("{BINARY_NAME}.exe")
    } else {
        BINARY_NAME.to_owned()
    };
    backend.join("target").join("debug").join(name)
}

/// Mode to use: the binary when asked, otherwise cargo-watch when installed.
pub fn choose_mode(
    no_watch: bool,
    cargo_watch_installed: bool,
    backend: &Path,
) -> BackendMode {
    if no_watch {
        BackendMode::Binary(debug_binary(backend))
    } else if cargo_watch_installed {
        BackendMode::Watch
    } else {
        BackendMode::Run
    }
}

/// Files whose change requires fetching and building dependencies again.
pub fn dependency_files(backend: &Path) -> Vec<PathBuf> {
    vec![backend.join("Cargo.toml"), backend.join("Cargo.lock")]
}

/// Creates `backend/.env` from `.env.example` on first run.
pub fn ensure_env_file(backend: &Path) -> Result<()> {
    let env = backend.join(".env");
    let example = backend.join(".env.example");
    if env.exists() {
        return Ok(());
    }
    if !example.exists() {
        bail!("backend/.env and backend/.env.example are both missing.");
    }
    fs::copy(&example, &env)
        .with_context(|| format!("Cannot create {}", env.display()))?;
    println!("[BCES] Created backend/.env from .env.example. Check your credentials.");
    Ok(())
}

/// Checks Cargo, builds the backend when its dependencies changed (or it was
/// never built), and returns how to run it. A compilation error stops the
/// launcher before anything is started.
pub fn prepare_backend(paths: &ProjectPaths, no_watch: bool) -> Result<BackendMode> {
    let backend = &paths.backend;
    if !tool_available(&CommandLine::new("cargo", &["--version"]), backend) {
        bail!(
            "Cargo is not available in this environment. Install Rust with rustup (https://rustup.rs) in the same OS where you run bces-dev."
        );
    }
    ensure_env_file(backend)?;

    let current = fingerprint(&dependency_files(backend));
    let binary = debug_binary(backend);
    if fingerprint_changed(&paths.backend_marker, &current) || !binary.is_file() {
        println!(
            "[BCES] Backend dependencies are new or changed; building the backend (cargo build)..."
        );
        run_visible(&CommandLine::new("cargo", &["build"]), backend).context(
            "The backend does not compile. Fix the errors above, then run bces-dev again.",
        )?;
        fs::write(&paths.backend_marker, &current)?;
    } else {
        println!(
            "[BCES] Backend dependencies are unchanged; skipping the initial build."
        );
    }

    let watch_installed =
        tool_available(&CommandLine::new("cargo", &["watch", "--version"]), backend);
    if !no_watch && !watch_installed {
        println!(
            "[BCES] cargo-watch is not installed: the backend will run without automatic reload."
        );
        println!("[BCES] Install it once with: cargo install cargo-watch --locked");
    }
    let mode = choose_mode(no_watch, watch_installed, backend);
    if no_watch {
        // The binary must match the current sources.
        run_visible(&CommandLine::new("cargo", &["build"]), backend).context(
            "The backend does not compile. Fix the errors above, then run bces-dev again.",
        )?;
    }
    Ok(mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watch_is_preferred_and_run_is_the_fallback() {
        let backend = Path::new("backend");
        assert_eq!(choose_mode(false, true, backend), BackendMode::Watch);
        assert_eq!(choose_mode(false, false, backend), BackendMode::Run);
        assert_eq!(
            choose_mode(true, true, backend),
            BackendMode::Binary(debug_binary(backend))
        );
        assert_eq!(BackendMode::Watch.command().display(), "cargo watch -x run");
        assert_eq!(BackendMode::Run.command().display(), "cargo run");
    }

    #[test]
    fn the_binary_lives_in_target_debug() {
        let binary = debug_binary(Path::new("backend"));
        assert!(binary.starts_with(Path::new("backend").join("target").join("debug")));
        assert_eq!(binary.extension().is_some(), cfg!(windows));
    }

    #[test]
    fn env_file_is_created_from_the_example() {
        let dir = tempfile::tempdir().unwrap();
        assert!(ensure_env_file(dir.path()).is_err());
        fs::write(dir.path().join(".env.example"), "PORT=8000").unwrap();
        ensure_env_file(dir.path()).unwrap();
        assert_eq!(fs::read_to_string(dir.path().join(".env")).unwrap(), "PORT=8000");
        fs::write(dir.path().join(".env"), "PORT=9000").unwrap();
        ensure_env_file(dir.path()).unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join(".env")).unwrap(),
            "PORT=9000",
            "never overwritten"
        );
    }

    #[test]
    fn dependency_changes_are_tracked_through_cargo_files() {
        let files = dependency_files(Path::new("backend"));
        assert!(files.iter().any(|file| file.ends_with("Cargo.toml")));
        assert!(files.iter().any(|file| file.ends_with("Cargo.lock")));
    }
}

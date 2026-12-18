//! Nuxt frontend (`frontend/`): Node.js and npm checks, `npm install` when the
//! dependencies change, and `npm run dev`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::project::{ProjectPaths, fingerprint, fingerprint_changed};
use crate::tools::{CommandLine, npm_program, run_visible, tool_available};

pub fn dependency_files(frontend: &Path) -> Vec<PathBuf> {
    vec![frontend.join("package.json"), frontend.join("package-lock.json")]
}

/// `npm run dev -- --port 3000`.
pub fn dev_command() -> CommandLine {
    CommandLine::new(npm_program(), &["run", "dev", "--", "--port", "3000"])
}

/// npm writes `node_modules/.package-lock.json`. The directory alone proves
/// nothing: Docker mode creates it empty to mount its volume.
pub fn needs_install(frontend: &Path, marker: &Path) -> bool {
    !frontend.join("node_modules").join(".package-lock.json").is_file()
        || fingerprint_changed(marker, &fingerprint(&dependency_files(frontend)))
}

pub fn prepare_frontend(paths: &ProjectPaths) -> Result<()> {
    let frontend = &paths.frontend;
    if !tool_available(&CommandLine::new("node", &["--version"]), frontend) {
        anyhow::bail!(
            "Node.js is not available in this environment. Install Node.js in the same OS where you run bces-dev."
        );
    }
    if !tool_available(&CommandLine::new(npm_program(), &["--version"]), frontend) {
        anyhow::bail!(
            "npm is not available in this environment. Install Node.js/npm in the same OS where you run bces-dev."
        );
    }
    // `npm ls` can fail on peer-dependency warnings with a complete
    // node_modules: the decision relies on the dependency files instead.
    if needs_install(frontend, &paths.frontend_marker) {
        println!(
            "[BCES] Frontend dependencies are missing or changed; running npm install..."
        );
        run_visible(&CommandLine::new(npm_program(), &["install"]), frontend)
            .context("npm install failed")?;
        fs::write(&paths.frontend_marker, fingerprint(&dependency_files(frontend)))?;
    } else {
        println!(
            "[BCES] Frontend dependencies are already installed; skipping npm install."
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_runs_when_modules_are_missing_or_files_change() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("marker");
        fs::write(dir.path().join("package.json"), "{}").unwrap();
        assert!(needs_install(dir.path(), &marker), "no node_modules");
        fs::create_dir(dir.path().join("node_modules")).unwrap();
        fs::write(&marker, fingerprint(&dependency_files(dir.path()))).unwrap();
        assert!(needs_install(dir.path(), &marker), "empty node_modules");
        fs::write(dir.path().join("node_modules/.package-lock.json"), "{}").unwrap();
        fs::remove_file(&marker).unwrap();
        assert!(needs_install(dir.path(), &marker), "no marker yet");
        fs::write(&marker, fingerprint(&dependency_files(dir.path()))).unwrap();
        assert!(!needs_install(dir.path(), &marker));
        fs::write(dir.path().join("package-lock.json"), "{\"lockfileVersion\": 3}")
            .unwrap();
        assert!(needs_install(dir.path(), &marker), "lock file changed");
    }

    #[test]
    fn nuxt_runs_on_port_3000() {
        assert_eq!(dev_command().args, vec!["run", "dev", "--", "--port", "3000"]);
    }
}

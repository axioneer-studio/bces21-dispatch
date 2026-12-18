//! Repository layout: project root discovery and the launcher's own files.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

/// A directory is the project root when it holds the Rust backend and the
/// Nuxt frontend.
pub fn is_project_root(path: &Path) -> bool {
    path.join("backend").join("Cargo.toml").is_file()
        && path.join("frontend").join("package.json").is_file()
}

/// Walks up from `start` (the repository root or any directory inside it,
/// such as `launcher/`) to the project root.
pub fn discover_project_root(start: &Path) -> Result<PathBuf> {
    let start = start.canonicalize().context("Cannot resolve current directory")?;
    if let Some(root) = start.ancestors().find(|candidate| is_project_root(candidate)) {
        return Ok(root.to_path_buf());
    }
    bail!(
        "Could not locate the BCES project root from {}. Run the launcher from the repository or pass --root <project-path>.",
        plain_path(&start).display()
    )
}

/// Resolves `--root`, or discovers the root from the current directory.
pub fn resolve_root(explicit: Option<&Path>, current_dir: &Path) -> Result<PathBuf> {
    match explicit {
        Some(path) => {
            let root = path
                .canonicalize()
                .with_context(|| format!("Cannot resolve --root {}", path.display()))?;
            if !root.join("backend").join("Cargo.toml").is_file() {
                bail!("backend/Cargo.toml not found under {}", root.display());
            }
            if !root.join("frontend").join("package.json").is_file() {
                bail!("frontend/package.json not found under {}", root.display());
            }
            Ok(root)
        }
        None => discover_project_root(current_dir),
    }
}

/// Paths used by the launcher for one checkout of the project.
#[derive(Clone, Debug)]
pub struct ProjectPaths {
    pub root: PathBuf,
    pub backend: PathBuf,
    pub frontend: PathBuf,
    /// Running processes (`processes.json`).
    pub state: PathBuf,
    /// Fingerprint of `Cargo.toml` + `Cargo.lock` after the last successful build.
    pub backend_marker: PathBuf,
    /// Fingerprint of `package.json` + `package-lock.json` after the last install.
    pub frontend_marker: PathBuf,
    /// PIDs of the shells opened in separate Linux terminals.
    pub backend_pid_file: PathBuf,
    pub frontend_pid_file: PathBuf,
}

/// Stable identifier of a checkout: two clones get separate launcher state.
pub fn project_id(root: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    root.to_string_lossy().to_lowercase().hash(&mut hasher);
    format!("{:x}", hasher.finish())
}

impl ProjectPaths {
    /// Layout for `root`, with launcher state under `cache_dir/bces-dev/<id>`.
    pub fn new(root: PathBuf, cache_dir: &Path) -> Self {
        let state_dir = cache_dir.join("bces-dev").join(project_id(&root));
        Self {
            backend: root.join("backend"),
            frontend: root.join("frontend"),
            state: state_dir.join("processes.json"),
            backend_marker: state_dir.join("backend-dependencies.hash"),
            frontend_marker: state_dir.join("frontend-dependencies.hash"),
            backend_pid_file: state_dir.join("backend-terminal.pid"),
            frontend_pid_file: state_dir.join("frontend-terminal.pid"),
            root,
        }
    }

    /// Launcher state directory of this checkout (no Compose file in it).
    pub fn state_dir(&self) -> PathBuf {
        self.state.parent().unwrap_or(&self.root).to_path_buf()
    }

    /// Layout in the user's cache directory (created if needed).
    pub fn in_user_cache(root: PathBuf) -> Result<Self> {
        let cache = dirs::cache_dir()
            .or_else(dirs::home_dir)
            .context("Cannot determine user cache directory")?;
        let paths = Self::new(root, &cache);
        if let Some(dir) = paths.state.parent() {
            fs::create_dir_all(dir)
                .with_context(|| format!("Cannot create {}", dir.display()))?;
        }
        Ok(paths)
    }
}

/// Fingerprint of the given files (missing files count as empty).
pub fn fingerprint(files: &[PathBuf]) -> String {
    let mut hasher = DefaultHasher::new();
    for file in files {
        file.file_name().hash(&mut hasher);
        fs::read(file).unwrap_or_default().hash(&mut hasher);
    }
    format!("{:x}", hasher.finish())
}

/// The stored fingerprint differs from `current` (or none was stored).
pub fn fingerprint_changed(marker: &Path, current: &str) -> bool {
    fs::read_to_string(marker).map(|previous| previous.trim() != current).unwrap_or(true)
}

/// Directory usable as a child process's working directory: Windows
/// extended-length paths (`\\?\A:\…`, `\\?\UNC\server\share`) are turned back
/// into regular ones, which `cmd.exe` (used by `npm.cmd`) accepts.
pub fn plain_path(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("backend/src")).unwrap();
        fs::create_dir_all(dir.path().join("frontend")).unwrap();
        fs::create_dir_all(dir.path().join("launcher/src")).unwrap();
        fs::write(dir.path().join("backend/Cargo.toml"), "[package]").unwrap();
        fs::write(dir.path().join("frontend/package.json"), "{}").unwrap();
        dir
    }

    #[test]
    fn root_is_found_from_the_root_and_from_launcher() {
        let project = fake_project();
        let root = project.path().canonicalize().unwrap();
        assert_eq!(discover_project_root(project.path()).unwrap(), root);
        assert_eq!(
            discover_project_root(&project.path().join("launcher/src")).unwrap(),
            root
        );
    }

    #[test]
    fn a_python_only_backend_is_not_a_project_root() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("backend")).unwrap();
        fs::create_dir_all(dir.path().join("frontend")).unwrap();
        fs::write(dir.path().join("backend/requirements.txt"), "fastapi").unwrap();
        fs::write(dir.path().join("frontend/package.json"), "{}").unwrap();
        assert!(discover_project_root(dir.path()).is_err());
    }

    #[test]
    fn explicit_roots_are_checked() {
        let project = fake_project();
        let root = resolve_root(Some(project.path()), Path::new(".")).unwrap();
        assert_eq!(root, project.path().canonicalize().unwrap());
        let empty = tempfile::tempdir().unwrap();
        let error = resolve_root(Some(empty.path()), Path::new(".")).unwrap_err();
        assert!(error.to_string().contains("backend/Cargo.toml"));
    }

    #[test]
    fn state_files_are_per_checkout() {
        let cache = Path::new("/cache");
        let a = ProjectPaths::new(PathBuf::from("/work/a"), cache);
        let b = ProjectPaths::new(PathBuf::from("/work/b"), cache);
        assert_ne!(a.state, b.state);
        assert_eq!(a.backend, PathBuf::from("/work/a/backend"));
        assert!(a.state.ends_with("processes.json"));
        assert_eq!(project_id(Path::new("/Work/A")), project_id(Path::new("/work/a")));
    }

    #[test]
    fn fingerprints_follow_file_contents() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Cargo.lock");
        fs::write(&file, "v1").unwrap();
        let first = fingerprint(std::slice::from_ref(&file));
        let marker = dir.path().join("marker");
        assert!(fingerprint_changed(&marker, &first));
        fs::write(&marker, &first).unwrap();
        assert!(!fingerprint_changed(&marker, &first));
        fs::write(&file, "v2").unwrap();
        assert!(fingerprint_changed(&marker, &fingerprint(&[file])));
    }

    #[test]
    fn extended_length_paths_are_made_plain() {
        assert_eq!(
            plain_path(Path::new(r"\\?\A:\project")),
            PathBuf::from(r"A:\project")
        );
        assert_eq!(
            plain_path(Path::new(r"\\?\UNC\server\share\bces")),
            PathBuf::from(r"\\server\share\bces")
        );
        assert_eq!(
            plain_path(Path::new("/home/user/bces")),
            PathBuf::from("/home/user/bces")
        );
    }
}

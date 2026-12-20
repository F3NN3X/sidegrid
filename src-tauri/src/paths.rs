// Where the app keeps its settings and logs, and where the installed resources live.

use std::path::{Path, PathBuf};

pub const IDENTIFIER: &str = sidegrid_server::env::APP_ID;
/// The identifier before Sidegrid: its folders move to this one's at the first start (`moves`).
pub const OLD_IDENTIFIER: &str = "dev.f3nn3x.infopanel-studio";
/// What the WebView2 profile does without when it moves: the browser's caches and crash reports, most of its size.
const WEBVIEW_CACHES: &[&str] =
    &["EBWebView/Default/Cache", "EBWebView/Default/Code Cache", "EBWebView/Default/GPUCache", "EBWebView/Crashpad"];

/// A folder to move (sidegrid_server::folder_move): from, to, and what stays behind.
pub type Move = (PathBuf, PathBuf, &'static [&'static str]);

/// The folders an install from before Sidegrid left, with where each goes, in the order they move (the local folder before the
/// data folder that goes inside it). `var` reads the environment: a folder a variable points elsewhere is a test run's own,
/// and none of it moves.
pub fn moves(var: impl Fn(&str) -> Option<String>) -> Vec<Move> {
    let var = |name: &str| var(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut found = Vec::new();
    if var("SIDEGRID_CONFIG_DIR").is_none() {
        if let Some(roaming) = var("APPDATA") {
            found.push((roaming.join(OLD_IDENTIFIER), roaming.join(IDENTIFIER), &[][..]));
        }
        if let Some(local) = var("LOCALAPPDATA") {
            found.push((local.join(OLD_IDENTIFIER), local.join(IDENTIFIER), WEBVIEW_CACHES));
        }
    }
    if let (None, None, Some(local)) = (var("DASHBOARD_DATA_DIR"), var("SIDEGRID_DATA_DIR"), var("LOCALAPPDATA")) {
        found.push((local.join("InfoPanel").join("Dashboard"), local.join(IDENTIFIER).join("Dashboard"), &[][..]));
    }
    found
}

#[derive(Debug, Clone)]
pub struct Paths {
    /// settings.json and the agents marker.
    pub config_dir: PathBuf,
    /// app.log, server.log, metrics.csv.
    pub log_dir: PathBuf,
    /// The installed resources: app/ (the built web app in dist/) and sidegrid-agent.exe.
    pub resource_dir: PathBuf,
    /// The server's data folder for test runs (SIDEGRID_DATA_DIR); None = server default.
    pub data_dir: Option<PathBuf>,
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The WebView2 user data folder for test runs: `EBWebView` under SIDEGRID_CONFIG_DIR when that is
/// set, so a test run never shares the installed app's profile (or its running browser process, which would
/// ignore this run's browser arguments). None = WebView2's default next to the app's local data.
pub fn webview_data_dir() -> Option<PathBuf> {
    env_path("SIDEGRID_CONFIG_DIR").map(|dir| dir.join("EBWebView"))
}

impl Paths {
    /// `%APPDATA%\<id>` for settings and `%LOCALAPPDATA%\<id>\logs` for logs, both under
    /// SIDEGRID_CONFIG_DIR when that is set.
    pub fn from_env(resource_dir: PathBuf) -> Self {
        let (config_dir, log_dir) = match env_path("SIDEGRID_CONFIG_DIR") {
            Some(dir) => (dir.clone(), dir.join("logs")),
            None => {
                let roaming = env_path("APPDATA").unwrap_or_else(std::env::temp_dir);
                let local = env_path("LOCALAPPDATA").unwrap_or_else(std::env::temp_dir);
                (roaming.join(IDENTIFIER), local.join(IDENTIFIER).join("logs"))
            }
        };
        Self { config_dir, log_dir, resource_dir, data_dir: env_path("SIDEGRID_DATA_DIR") }
    }

    pub fn app_dir(&self) -> PathBuf {
        self.resource_dir.join("app")
    }

    pub fn dist_dir(&self) -> PathBuf {
        self.app_dir().join("dist")
    }

    /// The hook and statusline forwarder the agents run.
    pub fn agent_exe(&self) -> PathBuf {
        self.resource_dir.join("sidegrid-agent.exe")
    }

    /// Present while the agent hooks are installed; the uninstaller only removes hooks then.
    pub fn agents_marker(&self) -> PathBuf {
        self.config_dir.join("agents-installed")
    }

    pub fn changelog(&self) -> PathBuf {
        self.resource_dir.join("CHANGELOG.md")
    }

    /// The server's data folder (dashboards, themes, assets): DASHBOARD_DATA_DIR as the app passes
    /// it, else the default `%LOCALAPPDATA%\dev.themely.sidegrid\Dashboard`.
    pub fn server_data_dir(&self) -> PathBuf {
        self.data_dir.clone().unwrap_or_else(sidegrid_server::env::default_data_dir)
    }

    /// The folders (and the settings file) the settings page may show in Explorer.
    pub fn revealable_roots(&self) -> Vec<PathBuf> {
        vec![self.config_dir.clone(), self.log_dir.clone(), self.server_data_dir()]
    }
}

/// True when `path` exists inside one of `roots` (or is one), after resolving `..` and links.
pub fn is_inside(path: &Path, roots: &[PathBuf]) -> bool {
    let Ok(path) = path.canonicalize() else {
        return false;
    };
    roots.iter().filter_map(|r| r.canonicalize().ok()).any(|root| path.starts_with(root))
}

/// A path as Windows tools want it: without the `\\?\` prefix Tauri's resource dir can carry.
pub fn display(path: &Path) -> String {
    let s = path.to_string_lossy();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_strips_the_verbatim_prefix() {
        assert_eq!(display(Path::new(r"\\?\C:\Apps\node.exe")), r"C:\Apps\node.exe");
        assert_eq!(display(Path::new(r"C:\x")), r"C:\x");
    }

    #[test]
    fn only_paths_inside_the_roots_are_revealable() {
        let base = std::env::temp_dir().join(format!("sidegrid-reveal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("logs");
        let other = base.join("other");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(root.join("app.log"), "").unwrap();
        std::fs::write(other.join("x.txt"), "").unwrap();
        let roots = vec![root.clone()];
        assert!(is_inside(&root.join("app.log"), &roots));
        assert!(is_inside(&root, &roots));
        assert!(!is_inside(&other.join("x.txt"), &roots));
        assert!(!is_inside(&root.join("..").join("other").join("x.txt"), &roots));
        assert!(!is_inside(&root.join("missing.log"), &roots));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resource_layout() {
        let p = Paths { config_dir: "c".into(), log_dir: "l".into(), resource_dir: PathBuf::from("r"), data_dir: None };
        assert_eq!(p.dist_dir(), Path::new("r/app/dist"));
        assert_eq!(p.agent_exe(), Path::new("r/sidegrid-agent.exe"));
        assert_eq!(p.changelog(), Path::new("r/CHANGELOG.md"));
        let test_run = Paths { data_dir: Some("d".into()), ..p };
        assert_eq!(test_run.server_data_dir(), Path::new("d"));
    }

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let pairs: Vec<(String, String)> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        move |name| pairs.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone())
    }

    #[test]
    fn moves_the_old_settings_local_and_data_folders_local_before_data() {
        let found = moves(env(&[("APPDATA", "R"), ("LOCALAPPDATA", "L")]));
        let paths: Vec<(PathBuf, PathBuf)> = found.iter().map(|(from, to, _)| (from.clone(), to.clone())).collect();
        let expected: Vec<(PathBuf, PathBuf)> = vec![
            ("R/dev.f3nn3x.infopanel-studio".into(), "R/dev.themely.sidegrid".into()),
            ("L/dev.f3nn3x.infopanel-studio".into(), "L/dev.themely.sidegrid".into()),
            (Path::new("L").join("InfoPanel").join("Dashboard"), Path::new("L/dev.themely.sidegrid").join("Dashboard")),
        ];
        assert_eq!(paths, expected);
        assert!(found[1].2.contains(&"EBWebView/Default/Cache"), "the browser's cache stays behind");
        assert!(found[0].2.is_empty() && found[2].2.is_empty());
    }

    #[test]
    fn a_test_runs_folders_never_move() {
        let found = moves(env(&[("APPDATA", "R"), ("LOCALAPPDATA", "L"), ("SIDEGRID_CONFIG_DIR", "c"), ("DASHBOARD_DATA_DIR", "d")]));
        assert!(found.is_empty(), "{found:?}");
        let found = moves(env(&[("LOCALAPPDATA", "L"), ("SIDEGRID_DATA_DIR", "d")]));
        assert_eq!(found.len(), 1, "only the local folder: {found:?}");
        assert_eq!(found[0].1, Path::new("L/dev.themely.sidegrid"));
        let found = moves(env(&[("APPDATA", ""), ("LOCALAPPDATA", "L"), ("SIDEGRID_CONFIG_DIR", "c")]));
        assert_eq!(found.len(), 1, "the data folder alone: {found:?}");
    }
}

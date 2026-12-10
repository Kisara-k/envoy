use std::path::PathBuf;

/// The folder for the cache database. `MAILROOM_HOME` overrides it (tests and dev runs set it so
/// they never touch real data); otherwise `%LOCALAPPDATA%\<app_name>`.
pub fn data_dir(app_name: &str) -> PathBuf {
    if let Some(home) = std::env::var_os("MAILROOM_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home);
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join(app_name)
}

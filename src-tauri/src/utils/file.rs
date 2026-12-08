use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::error::AppError;

pub fn ensure_dir(path: &Path) -> Result<(), AppError> {
    fs::create_dir_all(path)?;
    Ok(())
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        ensure_dir(parent)?;
    }
    let tmp = temp_sibling(path);
    {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    replace_file(&tmp, path)?;
    Ok(())
}

pub fn write_private(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        ensure_dir(parent)?;
    }
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

fn temp_sibling(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    path.with_file_name(format!(".{name}.{}.tmp", std::process::id()))
}

fn replace_file(tmp: &Path, dest: &Path) -> Result<(), AppError> {
    if fs::rename(tmp, dest).is_ok() {
        return Ok(());
    }
    #[cfg(windows)]
    {
        if dest.exists() {
            fs::remove_file(dest)?;
        }
        fs::rename(tmp, dest)?;
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        fs::rename(tmp, dest)?;
        Ok(())
    }
}

pub fn read_text(path: &Path) -> Result<String, AppError> {
    let bytes = fs::read(path)?;
    String::from_utf8(bytes).map_err(|_| AppError::message(format!("文件不是 UTF-8 编码: {}", path.display())))
}

pub fn open_path(path: &Path) -> Result<(), AppError> {
    if !path.exists() {
        return Err(AppError::message("路径不存在"));
    }
    let mut command = open_command();
    command.arg(path);
    command
        .spawn()
        .map_err(|err| AppError::message(format!("无法打开路径: {err}")))?;
    Ok(())
}

fn open_command() -> std::process::Command {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
    }
}

pub fn safe_join(base: &Path, name: &str) -> Result<PathBuf, AppError> {
    if name.is_empty() || name.starts_with('/') || name.starts_with('\\') || name.contains(':') {
        return Err(AppError::message("压缩包包含非法路径"));
    }
    let relative = Path::new(name);
    if relative
        .components()
        .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return Err(AppError::message("压缩包包含非法路径"));
    }
    Ok(base.join(relative))
}

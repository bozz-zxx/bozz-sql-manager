use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::database::{self, migrate, open_pool};
use crate::error::AppError;
use crate::utils::file::{ensure_dir, safe_join};
use crate::utils::time::local_stamp;

use super::state::AppState;

const FOLDERS: [&str; 3] = ["database", "sql", "exports"];

pub async fn backup(state: &AppState, output_path: &str) -> Result<String, AppError> {
    let output = PathBuf::from(output_path.trim());
    if output.as_os_str().is_empty() {
        return Err(AppError::message("请选择备份文件路径"));
    }
    let pool = state.pool().await;
    database::checkpoint(&pool).await?;
    if let Some(parent) = output.parent() {
        ensure_dir(parent)?;
    }
    let file = File::create(&output)?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for folder in FOLDERS {
        let base = state.data_dir.join(folder);
        if !base.exists() {
            continue;
        }
        collect_files(&base, folder, &mut zip, options)?;
    }
    zip.finish()?;
    Ok(format!("已备份到 {}", output.display()))
}

pub async fn restore(state: &AppState, zip_path: &str) -> Result<String, AppError> {
    let zip_path = PathBuf::from(zip_path.trim());
    if !zip_path.is_file() {
        return Err(AppError::message("备份文件不存在"));
    }
    let temp = state
        .data_dir
        .join(format!("restore-tmp-{}", uuid::Uuid::new_v4()));
    ensure_dir(&temp)?;
    let extracted = extract_archive(&zip_path, &temp);
    if let Err(error) = extracted {
        let _ = fs::remove_dir_all(&temp);
        return Err(error);
    }
    let metadata = temp.join("database").join("metadata.db");
    if !metadata.is_file() {
        let _ = fs::remove_dir_all(&temp);
        return Err(AppError::message("备份中没有 database/metadata.db"));
    }
    let validation = open_pool(&metadata).await;
    let test_pool = match validation {
        Ok(pool) => pool,
        Err(error) => {
            let _ = fs::remove_dir_all(&temp);
            return Err(error);
        }
    };
    if let Err(error) = sqlx::query("SELECT COUNT(*) FROM sql_files")
        .execute(&test_pool)
        .await
    {
        test_pool.close().await;
        let _ = fs::remove_dir_all(&temp);
        return Err(error.into());
    }
    test_pool.close().await;

    let backup_root = state
        .data_dir
        .join("backups")
        .join(format!("pre-restore-{}", local_stamp()));
    ensure_dir(&backup_root)?;
    let mut guard = state.db.write().await;
    guard.close().await;
    if let Err(error) = swap_folders(&state.data_dir, &temp, &backup_root) {
        let _ = swap_back(&state.data_dir, &backup_root);
        let pool = open_pool(&state.data_dir.join("database").join("metadata.db")).await?;
        migrate(&pool).await?;
        *guard = pool;
        let _ = fs::remove_dir_all(&temp);
        return Err(error);
    }
    let pool = match open_pool(&state.data_dir.join("database").join("metadata.db")).await {
        Ok(pool) => pool,
        Err(error) => {
            let _ = swap_back(&state.data_dir, &backup_root);
            let restored = open_pool(&state.data_dir.join("database").join("metadata.db")).await?;
            *guard = restored;
            let _ = fs::remove_dir_all(&temp);
            return Err(error);
        }
    };
    if let Err(error) = migrate(&pool).await {
        pool.close().await;
        let _ = swap_back(&state.data_dir, &backup_root);
        let restored = open_pool(&state.data_dir.join("database").join("metadata.db")).await?;
        migrate(&restored).await?;
        *guard = restored;
        let _ = fs::remove_dir_all(&temp);
        return Err(error);
    }
    *guard = pool;
    drop(guard);
    database::ensure_layout(&state.data_dir)?;
    let _ = fs::remove_dir_all(&temp);
    Ok(format!(
        "已恢复。恢复前的数据保存在 {}。密码仍留在本机，不会从备份中覆盖。",
        backup_root.display()
    ))
}

fn collect_files(
    base: &Path,
    prefix: &str,
    zip: &mut ZipWriter<File>,
    options: SimpleFileOptions,
) -> Result<(), AppError> {
    let mut stack = vec![(base.to_path_buf(), prefix.to_string())];
    while let Some((dir, folder)) = stack.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.ends_with("-wal") || name.ends_with("-shm") || name.ends_with(".tmp") {
                continue;
            }
            let stored = format!("{folder}/{name}");
            if path.is_dir() {
                stack.push((path, stored));
            } else if path.is_file() {
                zip.start_file(stored.replace('\\', "/"), options)?;
                let bytes = fs::read(&path)?;
                zip.write_all(&bytes)?;
            }
        }
    }
    Ok(())
}

fn extract_archive(zip_path: &Path, dest: &Path) -> Result<(), AppError> {
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        if name.ends_with('/') {
            continue;
        }
        let allowed = FOLDERS.iter().any(|folder| name.starts_with(&format!("{folder}/")));
        if !allowed {
            continue;
        }
        let target = safe_join(dest, &name)?;
        if let Some(parent) = target.parent() {
            ensure_dir(parent)?;
        }
        let mut output = File::create(&target)?;
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        output.write_all(&bytes)?;
    }
    Ok(())
}

fn swap_folders(data_dir: &Path, extracted: &Path, backup_root: &Path) -> Result<(), AppError> {
    for folder in FOLDERS {
        let current = data_dir.join(folder);
        if current.exists() {
            fs::rename(&current, backup_root.join(folder))?;
        }
        let incoming = extracted.join(folder);
        if incoming.exists() {
            fs::rename(&incoming, &current)?;
        } else {
            ensure_dir(&current)?;
        }
    }
    Ok(())
}

fn swap_back(data_dir: &Path, backup_root: &Path) -> Result<(), AppError> {
    for folder in FOLDERS {
        let current = data_dir.join(folder);
        let previous = backup_root.join(folder);
        if current.exists() {
            let failed = backup_root.join(format!("{folder}.failed"));
            let _ = fs::rename(&current, failed);
        }
        if previous.exists() {
            fs::rename(&previous, &current)?;
        }
    }
    Ok(())
}

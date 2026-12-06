use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::process;
use serde::Serialize;

use crate::config::services::Platform;
use crate::models::Project;
use crate::services::docker;

/// Free and used space on the disk that holds builds, screenshots, and backups.
#[derive(Serialize)]
pub struct HostDisk {
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Serialize)]
pub struct Backup {
    pub name: String,
    pub size_bytes: u64,
}

/// What the platform's own server looks like: showcase containers, disk, and backups. Each
/// part reads on its own, so Docker being down still shows the rest.
pub async fn index(platform: Section<Platform>) -> laravel::Result<Page> {
    let containers = docker::container_statuses().await.ok();
    let docker_disk = docker::disk_usage().await.ok();
    let host_disk = host_disk(&platform.builds_path).await;
    let backup = latest_backup(&platform.apps_db_backup_path).await;
    let databases = Project::query().filter(Project::database.is_not_null()).count().await?;

    Ok(inertia::render(
        "System/Index",
        props! { containers, docker_disk, host_disk, backup, databases },
    ))
}

async fn host_disk(path: &str) -> Option<HostDisk> {
    let _ = tokio::fs::create_dir_all(path).await;
    let result = process::run(["df", "-Pk", path]).await.ok()?;
    let line = result.output().lines().nth(1)?.to_owned();
    let columns: Vec<&str> = line.split_whitespace().collect();

    Some(HostDisk {
        total_bytes: columns.get(1)?.parse::<u64>().ok()? * 1024,
        free_bytes: columns.get(3)?.parse::<u64>().ok()? * 1024,
    })
}

/// The newest nightly dump; dated names sort oldest first.
async fn latest_backup(folder: &str) -> Option<Backup> {
    let mut entries = tokio::fs::read_dir(folder).await.ok()?;
    let mut newest: Option<(String, u64)> = None;
    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".sql.gz") {
            continue;
        }
        let size = entry
            .metadata()
            .await
            .map(|metadata| metadata.len())
            .unwrap_or_default();
        if newest.as_ref().is_none_or(|(current, _)| name > *current) {
            newest = Some((name, size));
        }
    }

    newest.map(|(name, size_bytes)| Backup { name, size_bytes })
}

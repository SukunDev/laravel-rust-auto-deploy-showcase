use std::path::{Path, PathBuf};

use laravel::model::create;
use laravel::prelude::*;
use laravel::process::Process;

use crate::config::services::Platform;
use crate::models::{EnvironmentVariable, Project};

/// The variables a provisioned database adds to production deploys.
pub const VARIABLES: [&str; 7] = [
    "DATABASE_URL",
    "DB_CONNECTION",
    "DB_HOST",
    "DB_PORT",
    "DB_DATABASE",
    "DB_USERNAME",
    "DB_PASSWORD",
];

/// The database and user name for a project. Slugs are `[a-z0-9-]`, at most 40 long, so the
/// name is a safe, unquoted Postgres identifier within its 63-character limit.
pub fn name_for(project: &Project) -> String {
    format!("app_{}", project.slug.replace('-', "_"))
}

/// Showcases share the database container's network, and the image accepts password sign-ins
/// over it. Without a password the superuser can only sign in over the container's own socket,
/// which is how the platform runs `psql`.
const LOCK_SUPERUSER: &str = "ALTER ROLE postgres PASSWORD NULL;\n";

/// Runs SQL as the superuser inside the shared database container. The SQL goes in on stdin,
/// so passwords never show in the host's process list.
async fn psql(platform: &Platform, sql: String) -> laravel::Result<()> {
    Process::new([
        "docker",
        "exec",
        "-i",
        &platform.apps_db_container,
        "psql",
        "-U",
        "postgres",
        "-v",
        "ON_ERROR_STOP=1",
        "-q",
    ])
    .input(sql)
    .run()
    .await?
    .ensure_successful()?;

    Ok(())
}

/// Creates the project's database and a user that owns it, and stores how to connect as
/// production environment variables, so every deploy receives them like any other variable.
/// Returns the database name.
pub async fn provision(platform: &Platform, project: &Project) -> laravel::Result<String> {
    let name = name_for(project);
    let password = laravel::str::random(32);

    // A leftover with this name can only be from a failed attempt or a deleted project, since
    // slugs are unique and the name is recorded only after this succeeds.
    psql(
        platform,
        format!(
            "{LOCK_SUPERUSER}\
             DROP DATABASE IF EXISTS {name} WITH (FORCE);\n\
             DROP ROLE IF EXISTS {name};\n\
             CREATE ROLE {name} LOGIN PASSWORD '{password}';\n\
             CREATE DATABASE {name} OWNER {name};\n\
             REVOKE ALL ON DATABASE {name} FROM PUBLIC;\n"
        ),
    )
    .await?;

    let host = platform.apps_db_container.as_str();
    let values = [
        format!("postgres://{name}:{password}@{host}:5432/{name}"),
        "pgsql".to_owned(),
        host.to_owned(),
        "5432".to_owned(),
        name.clone(),
        name.clone(),
        password,
    ];
    for (key, value) in VARIABLES.into_iter().zip(values) {
        create!(EnvironmentVariable {
            project,
            key,
            value: value.as_str(),
            production: true,
            preview: false,
        })
        .await?;
    }

    Ok(name)
}

/// Drops the project's database and user. Open connections from its running container are
/// closed. The environment variables are left for the caller to remove.
pub async fn drop(platform: &Platform, name: &str) -> laravel::Result<()> {
    psql(
        platform,
        format!("DROP DATABASE IF EXISTS {name} WITH (FORCE);\nDROP ROLE IF EXISTS {name};\n"),
    )
    .await
}

/// Dumps every project database into one gzipped file named after today's date, then deletes
/// all but the newest `APPS_DB_BACKUP_DAYS` dumps. Does nothing while no project has a
/// database. Returns the new dump's path.
pub async fn backup(platform: &Platform) -> laravel::Result<Option<PathBuf>> {
    if Project::query().filter(Project::database.is_not_null()).count().await? == 0 {
        return Ok(None);
    }

    let folder = Path::new(&platform.apps_db_backup_path);
    tokio::fs::create_dir_all(folder).await?;

    // Without pipefail a failed pg_dumpall still exits 0 through gzip, and an empty dump would
    // count as a night's backup while older, good ones are pruned.
    let dump = Process::new([
        "docker",
        "exec",
        &platform.apps_db_container,
        "sh",
        "-c",
        "set -o pipefail; pg_dumpall -U postgres | gzip",
    ])
    .timeout(30.minutes())
    .run()
    .await?
    .ensure_successful()?
    .output_bytes()
    .to_vec();

    // Written under a temporary name first, so a crash mid-write never leaves a cut-off dump
    // that looks complete.
    let path = folder.join(format!("{}.sql.gz", laravel::now().timestamp().strftime("%Y-%m-%d")));
    let partial = path.with_extension("gz.partial");
    tokio::fs::write(&partial, dump).await?;
    tokio::fs::rename(&partial, &path).await?;
    prune_backups(folder, platform.apps_db_backup_days).await?;

    Ok(Some(path))
}

async fn prune_backups(folder: &Path, keep: usize) -> laravel::Result<()> {
    let mut dumps = Vec::new();
    let mut entries = tokio::fs::read_dir(folder).await?;
    while let Some(entry) = entries.next_entry().await? {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".sql.gz") {
            dumps.push(entry.path());
        }
    }

    // Dated names sort oldest first.
    dumps.sort();
    let stale = dumps.len().saturating_sub(keep.max(1));
    for dump in &dumps[..stale] {
        tokio::fs::remove_file(dump).await?;
    }

    Ok(())
}

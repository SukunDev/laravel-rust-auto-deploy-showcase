mod caddy_sync;
mod inspire;

use laravel::prelude::*;
use laravel::schedule::{self, Schedule};

use crate::config::services::Platform;
use crate::services::{access_log, app_database, docker, scale_to_zero};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .call(demo_upkeep)
        .name("demo-upkeep")
        .every_minute()
        .without_overlapping_for(10.minutes());
    schedule.call(prune_build_cache).daily_at("03:00");
    schedule
        .call(backup_app_databases)
        .name("backup-app-databases")
        .daily_at("02:30")
        .without_overlapping();
    schedule.command("caddy:sync").every_five_minutes();
}

/// Reads new showcase visits from Caddy's log, then puts idle showcases to sleep. One task, in this
/// order, so a showcase is never stopped from a visit time that is a minute out of date.
pub async fn demo_upkeep() -> laravel::Result<()> {
    let config = laravel::config();
    let platform = config.section::<Platform>();

    access_log::ingest(platform).await?;
    scale_to_zero::sleep_idle(platform).await?;

    Ok(())
}

pub async fn backup_app_databases() -> laravel::Result<()> {
    let config = laravel::config();
    app_database::backup(config.section::<Platform>()).await?;

    Ok(())
}

pub async fn prune_build_cache() -> laravel::Result<()> {
    let config = laravel::config();
    docker::prune_build_cache(config.section::<Platform>().build_cache_hours).await
}

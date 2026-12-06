use laravel::config::Section;
use laravel::console::{Console, command};

use crate::config::services::Platform;
use crate::jobs::restore_routes;
use crate::services::caddy;

/// Route every running showcase that Caddy no longer knows about.
#[command("caddy:sync")]
async fn caddy_sync(console: &mut Console, platform: Section<Platform>) -> laravel::Result<()> {
    // Restoring routes matters more than visit counts, so a rejected log config doesn't stop it.
    match caddy::enable_access_log(&platform).await {
        Ok(true) => console.info("Caddy access log enabled."),
        Ok(false) => {}
        Err(error) => console.error(format!("Could not enable the Caddy access log: {error}")),
    }

    let restored = restore_routes(&platform).await?;

    if restored.is_empty() {
        console.info("Every showcase route is in place.");
    } else {
        for host in &restored {
            console.line(format!("Route restored: {}", platform.url_for(host)));
        }
        console.success(format!("{} route(s) restored.", restored.len()));
    }

    Ok(())
}

use laravel::cache;
use laravel::http::client;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::config::services::Platform;
use crate::models::{Deployment, DeploymentStatus, Project};
use crate::services::{caddy, docker};

/// The header Caddy adds to requests it sends to the wake page, so the page can't be used
/// directly to start every sleeping showcase.
pub const WAKE_HEADER: &str = "x-autodeploy-wake";

/// Longest a woken container may take to answer before the visitor is told to try again.
const WAKE_SECONDS: u64 = 30;

/// The lock that keeps a wake and a deploy's route switch for one subdomain apart. A build
/// holds `deploy:{host}` for minutes, so waking uses this one and stays quick during a build.
pub fn wake_lock(host: &str) -> String {
    format!("wake:{host}")
}

fn visited_key(host: &str) -> String {
    format!("demo:visited:{host}")
}

/// The secret in `WAKE_HEADER`, derived from the app key so it needs no setting of its own.
pub fn wake_secret() -> String {
    let config = laravel::config();
    let key = config.app.key.clone().unwrap_or_default();

    hex::encode(&Sha256::digest(format!("autodeploy-wake|{key}"))[..16])
}

/// Remembers when someone last visited a subdomain, keeping the later of this visit and the
/// one already known.
pub async fn mark_visited(host: &str, at: Timestamp) -> laravel::Result<()> {
    let known: Option<Timestamp> = cache::get(&visited_key(host)).await?;
    cache::put(&visited_key(host), known.map_or(at, |known| known.max(at)), 7.days()).await
}

/// The subdomains of every running deployment, so only real showcases are tracked.
pub async fn running_hosts() -> laravel::Result<Vec<String>> {
    let mut hosts = Vec::new();
    for deployment in Deployment::query()
        .filter(Deployment::status.eq(DeploymentStatus::Running))
        .get()
        .await?
    {
        let project = Project::find_or_fail(deployment.project_id).await?;
        hosts.push(deployment.host(&project));
    }

    Ok(hosts)
}

/// Stops the containers nobody visited for `SCALE_TO_ZERO_MINUTES`, counting from the last
/// visit or from when the deployment went live, and points their subdomains at the wake page.
/// A failure with one deployment is logged and the others still go to sleep. Returns the
/// hosts that went to sleep.
pub async fn sleep_idle(platform: &Platform) -> laravel::Result<Vec<String>> {
    if platform.scale_to_zero_minutes <= 0 {
        return Ok(Vec::new());
    }

    let awake = Deployment::query()
        .filter(
            Deployment::status.eq(DeploymentStatus::Running)
                & Deployment::container_name.is_not_null()
                & Deployment::asleep_at.is_null(),
        )
        .get()
        .await?;
    let mut slept = Vec::new();

    for deployment in awake {
        match sleep(platform, deployment.id).await {
            Ok(Some(host)) => slept.push(host),
            Ok(None) => {}
            Err(error) => tracing::error!(deployment = deployment.id, %error, "failed to put a showcase to sleep"),
        }
    }

    Ok(slept)
}

/// Puts one deployment to sleep if it is still idle, under the subdomain's deploy lock so it
/// never races a deploy of the same subdomain.
async fn sleep(platform: &Platform, id: i64) -> laravel::Result<Option<String>> {
    let Some(deployment) = Deployment::find(id).await? else {
        return Ok(None);
    };
    let project = Project::find_or_fail(deployment.project_id).await?;
    let host = deployment.host(&project);

    let result = cache::lock(&format!("deploy:{host}"), 2.minutes())?
        .get(async || {
            // Read again inside the lock: a deploy may have replaced it meanwhile.
            let Some(mut deployment) = Deployment::find(id).await? else {
                return Ok::<_, laravel::Error>(None);
            };
            if deployment.status != DeploymentStatus::Running || deployment.asleep_at.is_some() {
                return Ok(None);
            }

            let cutoff = laravel::now()
                .minus(platform.scale_to_zero_minutes.minutes())
                .timestamp();
            let visited: Option<Timestamp> = cache::get(&visited_key(&host)).await?;
            if visited
                .into_iter()
                .chain(deployment.finished_at)
                .max()
                .is_some_and(|active| active > cutoff)
            {
                return Ok(None);
            }

            // Route to the wake page first, so no visitor reaches a stopped container.
            caddy::route_to_wake(platform, &host, deployment.id).await?;
            update!(deployment {
                asleep_at: Some(laravel::now().timestamp())
            })
            .await?;
            docker::stop(&deployment.container_name.clone().unwrap_or_default()).await?;

            Ok(Some(host.clone()))
        })
        .await;

    Ok(result?.flatten())
}

/// How waking a deployment went.
#[derive(Debug, PartialEq)]
pub enum Wake {
    /// Its container answers and its subdomain points at it again.
    Awake,
    /// Someone else is waking or deploying it right now.
    Busy,
}

/// Starts a sleeping deployment's container, waits until it answers, and points its subdomain
/// back at it. Several visitors may arrive at once, so this takes the subdomain's wake lock and
/// gives up with `Busy` when someone else holds it. A deploy that already moved the subdomain
/// to its new container takes the same lock to do so, and is never undone.
pub async fn wake(platform: &Platform, deployment: &Deployment) -> laravel::Result<Wake> {
    if deployment.asleep_at.is_none() {
        return Ok(Wake::Awake);
    }

    let project = Project::find_or_fail(deployment.project_id).await?;
    let host = deployment.host(&project);
    let id = deployment.id;

    let result = cache::lock(&wake_lock(&host), 3.minutes())?
        .get(async || {
            let Some(mut deployment) = Deployment::find(id).await? else {
                return Ok::<_, laravel::Error>(());
            };
            if deployment.status != DeploymentStatus::Running
                || deployment.asleep_at.is_none()
                || !caddy::routes_to_wake(platform, &host, id).await?
            {
                return Ok(());
            }

            let container = deployment.container_name.clone().unwrap_or_default();
            let port = docker::app_port(&deployment.image_tag(&project))
                .await?
                .ok_or_else(|| laravel::Error::msg(format!("image `{host}` no longer exists")))?;
            let upstream = format!("{container}:{port}");

            docker::start(&container).await?;
            wait_until_answering(platform, id, &upstream, &host).await?;
            caddy::route(platform, &host, &upstream).await?;
            mark_visited(&host, laravel::now().timestamp()).await?;
            update!(deployment { asleep_at: None }).await?;

            Ok(())
        })
        .await;

    Ok(match result? {
        Some(()) => Wake::Awake,
        None => Wake::Busy,
    })
}

/// Probes a started container through a temporary Caddy route until it answers below 500,
/// the same test a deploy passes, so visitors never land on an app that is still booting.
async fn wait_until_answering(platform: &Platform, id: i64, upstream: &str, host: &str) -> laravel::Result<()> {
    if platform.caddy_http_url.is_empty() {
        return Ok(());
    }

    let probe = format!("hc-{id}");
    caddy::probe(platform, &probe, upstream, host).await?;

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(WAKE_SECONDS);
    let mut answered = false;
    while std::time::Instant::now() < deadline {
        let response = client::get(&platform.caddy_http_url)
            .header("host", format!("{probe}.{}", platform.domain))
            .timeout(3.seconds())
            .await;
        if response.is_ok_and(|response| response.status().as_u16() < 500) {
            answered = true;
            break;
        }
        laravel::task::sleep(1.seconds()).await;
    }

    caddy::unroute(platform, &probe).await?;

    if answered {
        Ok(())
    } else {
        Err(laravel::Error::msg(format!(
            "the container did not answer within {WAKE_SECONDS} seconds of starting"
        )))
    }
}

use laravel::http::client;
use serde_json::json;

use crate::config::services::Platform;
use crate::services::{access_log, scale_to_zero};

const ACCESS_LOGGER: &str = "autodeploy_access";

/// Routes `{host}.{domain}` to `upstream`, replacing any earlier route for the same host.
///
/// `X-Frame-Options` is dropped from responses: the showcase page and the dashboard show showcases
/// in an iframe from another origin, and frameworks such as Laravel Rust send `SAMEORIGIN` by
/// default, which would leave the preview blank.
pub async fn route(platform: &Platform, host: &str, upstream: &str) -> laravel::Result<()> {
    put_route(
        platform,
        host,
        json!([{
            "handler": "reverse_proxy",
            "upstreams": [{ "dial": upstream }],
            "headers": { "response": { "delete": ["X-Frame-Options"] } },
        }]),
    )
    .await
}

/// A temporary route `{probe}.{domain}` to a container that is not live yet, for checking it
/// answers. The app sees the showcase's real host, as visitors will send it: Laravel Rust, for
/// one, answers any other host with 400 in production.
pub async fn probe(platform: &Platform, probe: &str, upstream: &str, host: &str) -> laravel::Result<()> {
    put_route(
        platform,
        probe,
        json!([{
            "handler": "reverse_proxy",
            "upstreams": [{ "dial": upstream }],
            "headers": { "request": { "set": { "Host": [format!("{host}.{}", platform.domain)] } } },
        }]),
    )
    .await
}

/// Sends every request for a stopped showcase to this app's wake page, which starts the
/// container again. The path names the deployment, and the Host header is the app's own,
/// since the app only answers requests for its own host.
pub async fn route_to_wake(platform: &Platform, host: &str, deployment_id: i64) -> laravel::Result<()> {
    put_route(
        platform,
        host,
        json!([
            { "handler": "rewrite", "uri": format!("/wake/{deployment_id}") },
            {
                "handler": "reverse_proxy",
                "upstreams": [{ "dial": platform.wake_upstream }],
                "headers": { "request": { "set": {
                    "Host": [access_log::site_host()],
                    scale_to_zero::WAKE_HEADER: [scale_to_zero::wake_secret()],
                } } },
            },
        ]),
    )
    .await
}

async fn put_route(platform: &Platform, host: &str, handle: serde_json::Value) -> laravel::Result<()> {
    unroute(platform, host).await?;

    let route = json!({
        "@id": route_id(host),
        "match": [{ "host": [format!("{host}.{}", platform.domain)] }],
        "handle": handle,
        "terminal": true,
    });

    // PUT on an array index inserts before it, keeping the 404 fallback route last...
    let response = client::put(format!(
        "{}/config/apps/http/servers/apps/routes/0",
        platform.caddy_admin_url
    ))
    .json(route)
    .await?;

    if response.failed() {
        return Err(laravel::Error::msg(format!(
            "Caddy rejected the route for `{host}`: {}",
            response.text()
        )));
    }

    Ok(())
}

pub async fn unroute(platform: &Platform, host: &str) -> laravel::Result<()> {
    let response = client::delete(format!("{}/id/{}", platform.caddy_admin_url, route_id(host))).await?;

    if response.failed() && response.status() != 404 {
        return Err(laravel::Error::msg(format!(
            "Caddy could not remove the route for `{host}`: {}",
            response.text()
        )));
    }

    Ok(())
}

/// Sends the showcase server's access log to a file the platform reads for demo visits. Caddy
/// resumes from its autosaved config, so this is applied through the API rather than relying
/// on `caddy.json`. Returns whether anything changed.
pub async fn enable_access_log(platform: &Platform) -> laravel::Result<bool> {
    let base = &platform.caddy_admin_url;
    // Caddy, running as root, would otherwise create the file readable by root only.
    let logger = json!({
        "writer": {
            "output": "file",
            "filename": access_log::CONTAINER_LOG,
            "mode": "0644",
            "roll_size_mb": 20,
            "roll_keep": 2,
        },
        "encoder": { "format": "json" },
        "include": [format!("http.log.access.{ACCESS_LOGGER}")],
    });

    let current: serde_json::Value = client::get(format!("{base}/config/logging/logs/{ACCESS_LOGGER}"))
        .await?
        .json()
        .unwrap_or_default();
    if current == logger {
        return Ok(false);
    }

    let mut logging: serde_json::Value = client::get(format!("{base}/config/logging"))
        .await?
        .json()
        .unwrap_or_default();
    if !logging.is_object() {
        logging = json!({});
    }
    logging["logs"][ACCESS_LOGGER] = logger;

    for (path, body) in [
        ("config/logging", logging),
        (
            "config/apps/http/servers/apps/logs",
            json!({ "default_logger_name": ACCESS_LOGGER }),
        ),
    ] {
        let response = client::post(format!("{base}/{path}")).json(body).await?;
        if response.failed() {
            return Err(laravel::Error::msg(format!(
                "Caddy rejected the access log config: {}",
                response.text()
            )));
        }
    }

    Ok(true)
}

/// Whether the subdomain still points at this deployment's wake page, rather than at a deploy
/// that replaced it while it slept.
pub async fn routes_to_wake(platform: &Platform, host: &str, deployment_id: i64) -> laravel::Result<bool> {
    let response = client::get(format!("{}/id/{}", platform.caddy_admin_url, route_id(host))).await?;
    if !response.successful() {
        return Ok(false);
    }
    let route: serde_json::Value = serde_json::from_str(&response.text()).unwrap_or_default();

    Ok(route["handle"][0]["uri"] == format!("/wake/{deployment_id}"))
}

pub async fn has_route(platform: &Platform, host: &str) -> laravel::Result<bool> {
    let response = client::get(format!("{}/id/{}", platform.caddy_admin_url, route_id(host))).await?;

    Ok(response.successful())
}

fn route_id(host: &str) -> String {
    format!("showcase-{host}")
}

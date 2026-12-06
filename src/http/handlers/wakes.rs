use laravel::config::Section;
use laravel::prelude::*;
use laravel::view::Html;

use crate::config::services::Platform;
use crate::models::{Deployment, DeploymentStatus};
use crate::services::scale_to_zero::{self, Wake};

/// Where Caddy sends a visit to a sleeping showcase. The visitor waits while the container
/// starts, then the page reloads into the showcase. Answers are 503 so neither crawlers nor
/// the demo visit counter take the page for the showcase itself.
pub async fn show(Params(id): Params<i64>, platform: Section<Platform>, request: Request) -> laravel::Result<Response> {
    let from_caddy = request.header(scale_to_zero::WAKE_HEADER) == Some(scale_to_zero::wake_secret().as_str());
    let deployment = Deployment::find(id)
        .await?
        .filter(|deployment| deployment.status == DeploymentStatus::Running);

    let (Some(deployment), true) = (deployment, from_caddy) else {
        return Ok(page("This demo is no longer available.", None).with_status(StatusCode::NOT_FOUND));
    };

    let (message, reload) = match scale_to_zero::wake(&platform, &deployment).await {
        Ok(Wake::Awake) => ("Starting the demo…", 1),
        Ok(Wake::Busy) => ("Starting the demo…", 3),
        Err(error) => {
            tracing::error!(deployment = id, %error, "failed to wake a sleeping showcase");
            ("The demo could not start. Reload this page in a moment.", 0)
        }
    };

    Ok(page(message, (reload > 0).then_some(reload))
        .with_status(StatusCode::SERVICE_UNAVAILABLE)
        .with_header("retry-after", reload.max(30).to_string()))
}

fn page(message: &str, reload_after: Option<u32>) -> Html {
    let (refresh, dot) = match reload_after {
        Some(seconds) => (
            format!(r#"<meta http-equiv="refresh" content="{seconds}">"#),
            r#"<span class="dot"></span>"#,
        ),
        None => (String::new(), ""),
    };

    Html::raw(format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex">
{refresh}
<title>{message}</title>
<style>
body {{ margin: 0; min-height: 100vh; display: grid; place-items: center; background: #f4f5f9; color: #1c2140;
       font: 500 1.05rem/1.5 ui-sans-serif, system-ui, sans-serif; }}
main {{ display: flex; flex-direction: column; align-items: center; gap: 1rem; padding: 2rem; text-align: center; }}
.dot {{ width: 14px; height: 14px; border-radius: 50%; background: #f2b705; animation: pulse 1s ease-in-out infinite alternate; }}
small {{ color: #4a5072; }}
@keyframes pulse {{ to {{ transform: scale(1.8); opacity: .4; }} }}
</style>
</head>
<body><main>{dot}<p>{message}</p><small>Autodeploy</small></main></body>
</html>"#
    ))
}

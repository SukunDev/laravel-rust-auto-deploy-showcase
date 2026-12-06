use laravel::model::update;
use laravel::prelude::*;
use sha2::{Digest, Sha256};

use crate::models::Project;

/// The hash a deploy hook's secret is stored and looked up by.
pub fn digest(token: &str) -> String {
    hex::encode(Sha256::digest(token))
}

/// Makes a new deploy hook URL, replacing any earlier one. The URL is flashed once, since only
/// its hash is kept.
pub async fn store(mut project: Project) -> laravel::Result<Redirect> {
    let token = laravel::str::random(40);
    update!(project {
        deploy_hook: Some(digest(&token))
    })
    .await?;

    let url = format!(
        "{}/api/deploy-hooks/{token}",
        laravel::config().app.url.trim_end_matches('/')
    );

    Ok(Redirect::back().with("deploy_hook", url).with(
        "status",
        "Deploy hook created. Copy the URL now: it will not be shown again.",
    ))
}

pub async fn destroy(mut project: Project) -> laravel::Result<Redirect> {
    update!(project { deploy_hook: None }).await?;

    Ok(Redirect::back().with("status", "Deploy hook revoked."))
}

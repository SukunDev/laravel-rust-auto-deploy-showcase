use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::project_deploy_hooks::digest;
use crate::jobs::queue_deployment;
use crate::models::Project;

/// Deploys a project's production branch when its secret deploy hook URL is called, for
/// repositories without push webhooks or for redeploying from another service.
pub async fn store(Params(token): Params<String>) -> laravel::Result<Json<Value>> {
    let project = Project::first_where(Project::deploy_hook.eq(digest(&token)))
        .await?
        .or_abort(404)?;
    let deployment = queue_deployment(&project, &project.branch.clone()).await?;

    Ok(Json(json!({
        "deployment": deployment.id,
        "project": project.slug,
        "branch": project.branch,
    })))
}

use laravel::config::Section;
use laravel::model::update;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::config::services::{GitHub, Platform};
use crate::jobs::{queue_deployment, take_down};
use crate::models::{Deployment, DeploymentEnvironment, DeploymentStatus, Project, deployment::preview_host};
use crate::services::github;

/// GitHub App push events: a push to the production branch redeploys production, a push
/// to any other branch deploys its preview, and deleting a branch takes its preview down.
pub async fn github(
    github: Section<GitHub>,
    platform: Section<Platform>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let Some(secret) = github.webhook_secret.as_deref() else {
        return Err(laravel::abort(404));
    };

    let payload = request.content().or_abort(400)?;
    let signature = request.header("x-hub-signature-256").unwrap_or_default();

    if !github::verify_signature(secret, payload.as_ref(), signature) {
        return Err(laravel::abort(401));
    }

    let event: Value = serde_json::from_slice(payload.as_ref())?;

    if request.header("x-github-event") != Some("push") {
        return Ok(Json(json!({ "ignored": true })));
    }

    let Some(branch) = event["ref"]
        .as_str()
        .and_then(|reference| reference.strip_prefix("refs/heads/"))
    else {
        return Ok(Json(json!({ "ignored": true })));
    };
    let repository = event["repository"]["full_name"].as_str().unwrap_or_default();

    let projects = Project::query()
        .filter(Project::github_repo.eq(repository))
        .get()
        .await?;

    let mut deployments = Vec::new();

    for project in &projects {
        if event["deleted"] == true {
            remove_preview(&platform, project, branch).await?;
        } else {
            deployments.push(queue_deployment(project, branch).await?.id);
        }
    }

    Ok(Json(json!({ "deployments": deployments })))
}

async fn remove_preview(platform: &Platform, project: &Project, branch: &str) -> laravel::Result<()> {
    if branch == project.branch {
        return Ok(());
    }

    take_down(platform, project, Some(&preview_host(branch, &project.slug))).await?;

    update!(Deployment::query().filter(
        Deployment::project_id.eq(project.id)
            & Deployment::environment.eq(DeploymentEnvironment::Preview)
            & Deployment::branch.eq(branch)
            & Deployment::status.eq(DeploymentStatus::Running)
    ) {
        status: DeploymentStatus::Superseded,
    })
    .await?;

    Ok(())
}

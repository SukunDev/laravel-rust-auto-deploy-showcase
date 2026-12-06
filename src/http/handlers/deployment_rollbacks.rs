use laravel::model::create;
use laravel::prelude::*;

use crate::http::handlers::project_deployments;
use crate::jobs::DeployProject;
use crate::models::{Deployment, DeploymentEnvironment, Project};

/// Puts the previous production deployment back live by running its kept image again.
pub async fn store(project: Project, deployment: Deployment) -> laravel::Result<Redirect> {
    let target = project.rollback_target().await?;

    if target.as_ref().map(|target| target.id) != Some(deployment.id) {
        return Ok(Redirect::back().with(
            "status",
            "Only the previous production deployment can be rolled back to.",
        ));
    }

    let rollback = create!(Deployment {
        project: &project,
        branch: &deployment.branch,
        environment: DeploymentEnvironment::Production,
        rollback_of: deployment.id,
        framework: deployment.framework.clone(),
        commit_sha: deployment.commit_sha.clone(),
        commit_message: deployment.commit_message.clone(),
    })
    .await?;

    DeployProject {
        deployment: rollback.clone(),
    }
    .dispatch()
    .await?;

    Ok(redirect!(project_deployments::show, (&project, &rollback)))
}

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::projects::DeploymentRow;
use crate::jobs::queue_deployment;
use crate::models::{Deployment, Project};

#[laravel::input]
#[validate(authenticated)]
pub struct NewDeployment {
    /// Leave empty to redeploy the production branch.
    #[validate(max_length(100), regex(r"\A[A-Za-z0-9._/-]+\z"))]
    pub branch: Option<String>,
}

pub async fn store(project: Project, Valid(input): Valid<NewDeployment>) -> laravel::Result<Redirect> {
    let branch = input.branch.unwrap_or_else(|| project.branch.clone());
    let deployment = queue_deployment(&project, &branch).await?;

    Ok(redirect!(show, (&project, &deployment)))
}

pub async fn show(project: Project, deployment: Deployment) -> laravel::Result<Page> {
    let row = DeploymentRow::new(&deployment, &project);
    let first = Deployment::query()
        .filter(Deployment::project_id.eq(project.id))
        .count()
        .await?
        == 1;

    Ok(inertia::render(
        "Deployments/Show",
        props! {
            project,
            deployment => row,
            log => deployment.log,
            first,
        },
    ))
}

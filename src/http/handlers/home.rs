use std::collections::HashMap;

use laravel::head::{self, Head, OgImage};
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::models::{Deployment, DeploymentEnvironment, DeploymentStatus, Project};

#[derive(Serialize)]
pub struct Showcase {
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub framework: Option<String>,
    pub url: String,
    pub screenshot_url: Option<String>,
}

/// The newest running production deployment of each project.
async fn live_deployments() -> laravel::Result<HashMap<i64, Deployment>> {
    let live = Deployment::query()
        .filter(
            Deployment::status.eq(DeploymentStatus::Running)
                & Deployment::environment.eq(DeploymentEnvironment::Production),
        )
        .latest(Deployment::id)
        .get()
        .await?;

    let mut by_project = HashMap::new();
    for deployment in live {
        by_project.entry(deployment.project_id).or_insert(deployment);
    }

    Ok(by_project)
}

/// The listed projects whose production site is live, newest first.
pub async fn showcases() -> laravel::Result<Vec<Showcase>> {
    let live = live_deployments().await?;

    let showcases = Project::query()
        .filter(Project::listed.eq(true) & Project::id.is_in(live.keys().copied().collect::<Vec<_>>()))
        .latest(Project::id)
        .get()
        .await?
        .into_iter()
        .map(|project| {
            let deployment = &live[&project.id];

            Showcase {
                framework: deployment.framework.clone().or(project.framework.clone()),
                screenshot_url: deployment.screenshot_url(),
                url: project.url(),
                name: project.name,
                slug: project.slug,
                description: project.description,
            }
        })
        .collect();

    Ok(showcases)
}

pub async fn show() -> laravel::Result<Page> {
    let showcases = showcases().await?;

    let mut meta = Head::new()
        .exact_title("Live showcases")
        .description("Websites built and deployed automatically from Git, running live.");
    if let Some(screenshot) = showcases.iter().find_map(|showcase| showcase.screenshot_url.as_deref()) {
        meta = meta.og_image(OgImage::new(screenshot).alt("A live showcase"));
    }
    head::merge(meta);

    Ok(inertia::render("Home", props! { showcases }))
}

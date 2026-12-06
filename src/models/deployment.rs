use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::config::services::Platform;
use crate::models::Project;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DeploymentStatus {
    Queued,
    Building,
    Running,
    Failed,
    Superseded,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DeploymentEnvironment {
    #[default]
    Production,
    Preview,
}

#[model]
pub struct Deployment {
    pub id: i64,
    pub project_id: i64,
    #[default]
    pub status: DeploymentStatus,
    #[default]
    pub environment: DeploymentEnvironment,
    pub branch: String,
    pub framework: Option<String>,
    pub commit_sha: Option<String>,
    pub commit_message: Option<String>,
    pub container_name: Option<String>,
    pub screenshot: Option<String>,
    #[default]
    pub log: String,
    pub error: Option<String>,
    /// The earlier deployment whose image this one runs again, without a build.
    pub rollback_of: Option<i64>,
    pub started_at: Option<Timestamp>,
    pub finished_at: Option<Timestamp>,
    /// When an idle container was stopped to save memory; the next visit starts it again.
    pub asleep_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub project: BelongsTo<Project>,
}

/// A DNS label holds at most 63 characters, and wildcard certificates cover only one level,
/// so a preview lives at `{branch}--{slug}` rather than in a subdomain of its own.
const MAX_LABEL: usize = 63;

impl Deployment {
    /// The subdomain label this deployment is served under.
    pub fn host(&self, project: &Project) -> String {
        match self.environment {
            DeploymentEnvironment::Production => project.slug.clone(),
            DeploymentEnvironment::Preview => preview_host(&self.branch, &project.slug),
        }
    }

    pub fn url(&self, project: &Project) -> String {
        laravel::config().section::<Platform>().url_for(&self.host(project))
    }

    pub fn image_tag(&self, project: &Project) -> String {
        format!("autodeploy/{}:{}", project.slug, self.id)
    }

    pub fn container_name_for(&self, project: &Project) -> String {
        format!("app-{}-{}", self.host(project), self.id)
    }

    pub fn screenshot_url(&self) -> Option<String> {
        self.screenshot.as_ref().map(|path| format!("/storage/{path}"))
    }
}

pub fn preview_host(branch: &str, slug: &str) -> String {
    let mut label = String::new();

    for character in branch.to_lowercase().chars() {
        if character.is_ascii_alphanumeric() {
            label.push(character);
        } else if !label.ends_with('-') {
            label.push('-');
        }
    }

    let room = MAX_LABEL.saturating_sub(slug.len() + 2);
    let label = label.trim_matches('-');
    let label = label[..label.len().min(room)].trim_end_matches('-');

    format!("{}--{slug}", if label.is_empty() { "preview" } else { label })
}

#[factory(Deployment)]
pub struct DeploymentFactory;

impl DeploymentFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Deployment> {
        create!(Deployment {
            project: Project::factory(),
            branch: "main",
        })
    }
}

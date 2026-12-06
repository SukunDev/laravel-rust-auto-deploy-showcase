use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::config::services::{GitHub, Platform};
use crate::http::handlers::project_deployments;
use crate::jobs::{queue_deployment, take_down};
use crate::models::{Deployment, DeploymentEnvironment, DeploymentStatus, EnvironmentVariable, Project, User};
use crate::services::app_database;
use crate::services::frameworks::{Framework, PackageManager, Preset};
use crate::services::github::Detection;
use crate::services::github::{self, Installation, Repository};

#[laravel::input]
pub struct Variable {
    #[validate(
        required,
        max_length(255),
        regex(r"\A[A-Za-z_][A-Za-z0-9_]*\z"),
        not_one_of(
            "PATH",
            "HOME",
            "HOSTNAME",
            "DOCKER_HOST",
            "DOCKER_BUILDKIT",
            "DOCKER_CONFIG",
            "DOCKER_CONTEXT"
        )
    )]
    pub key: String,
    #[validate(required, max_length(32768))]
    pub value: String,
    pub production: Option<bool>,
    pub preview: Option<bool>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewProject {
    #[validate(required, max_length(100))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(
        required,
        max_length(40),
        regex(r"\A[a-z0-9]+(-[a-z0-9]+)*\z"),
        not_one_of("create", "www", "admin"),
        unique(Project::slug)
    )]
    pub slug: String,
    #[validate(required, max_length(255), url("https", "http"))]
    pub repo_url: String,
    #[validate(max_length(200), regex(r"\A[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+\z"))]
    pub github_repo: Option<String>,
    #[validate(required, max_length(100), regex(r"\A[A-Za-z0-9._/-]+\z"))]
    pub branch: String,
    #[validate(max_length(500))]
    pub description: Option<String>,
    #[validate(one_of("next", "vite", "laravel", "laravel_rust", "static", "dockerfile"))]
    pub framework: Option<String>,
    // Path segments never start with a dot, so `..` can't climb out of the checkout...
    #[validate(
        max_length(255),
        regex(r"\A[A-Za-z0-9_-][A-Za-z0-9._-]*(/[A-Za-z0-9_-][A-Za-z0-9._-]*)*\z")
    )]
    pub root_directory: Option<String>,
    #[validate(max_length(255))]
    pub build_command: Option<String>,
    #[validate(
        max_length(255),
        regex(r"\A[A-Za-z0-9_-][A-Za-z0-9._-]*(/[A-Za-z0-9_-][A-Za-z0-9._-]*)*\z")
    )]
    pub output_directory: Option<String>,
    #[validate(max_items(100))]
    pub environment: Option<Vec<Variable>>,
}

#[laravel::input(fills = Project)]
#[validate(authenticated)]
pub struct ProjectSettings {
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(required, max_length(100), regex(r"\A[A-Za-z0-9._/-]+\z"))]
    pub branch: String,
    #[validate(max_length(500))]
    pub description: Option<String>,
    #[validate(one_of("next", "vite", "laravel", "laravel_rust", "static", "dockerfile"))]
    pub framework: Option<String>,
    #[validate(
        max_length(255),
        regex(r"\A[A-Za-z0-9_-][A-Za-z0-9._-]*(/[A-Za-z0-9_-][A-Za-z0-9._-]*)*\z")
    )]
    pub root_directory: Option<String>,
    #[validate(max_length(255))]
    pub build_command: Option<String>,
    #[validate(
        max_length(255),
        regex(r"\A[A-Za-z0-9_-][A-Za-z0-9._-]*(/[A-Za-z0-9_-][A-Za-z0-9._-]*)*\z")
    )]
    pub output_directory: Option<String>,
    /// Whether the public showcase page lists the project.
    #[serde(default)]
    pub listed: bool,
}

#[laravel::query]
pub struct NewProjectQuery {
    installation: Option<u64>,
    /// A GitHub repository to configure, as `owner/name`.
    repo: Option<String>,
    /// Any public Git URL to configure, for repositories outside the GitHub App.
    url: Option<String>,
}

#[derive(Serialize)]
pub struct DeploymentRow {
    pub id: i64,
    pub status: DeploymentStatus,
    pub environment: DeploymentEnvironment,
    pub branch: String,
    pub framework: Option<String>,
    pub commit_sha: Option<String>,
    pub commit_message: Option<String>,
    pub error: Option<String>,
    pub rollback_of: Option<i64>,
    /// Stopped while nobody visits it, until the next visit starts it again.
    pub asleep: bool,
    pub url: String,
    pub screenshot_url: Option<String>,
    pub created_at: Timestamp,
    pub started_at: Option<Timestamp>,
    pub finished_at: Option<Timestamp>,
}

impl DeploymentRow {
    pub fn new(deployment: &Deployment, project: &Project) -> Self {
        Self {
            id: deployment.id,
            status: deployment.status,
            environment: deployment.environment,
            branch: deployment.branch.clone(),
            framework: deployment.framework.clone(),
            commit_sha: deployment.commit_sha.clone(),
            commit_message: deployment.commit_message.clone(),
            error: deployment.error.clone(),
            rollback_of: deployment.rollback_of,
            asleep: deployment.asleep_at.is_some(),
            url: deployment.url(project),
            screenshot_url: deployment.screenshot_url(),
            created_at: deployment.created_at,
            started_at: deployment.started_at,
            finished_at: deployment.finished_at,
        }
    }
}

#[derive(Serialize)]
pub struct ProjectCard {
    pub project: Project,
    pub url: String,
    pub production: Option<DeploymentRow>,
    pub latest: Option<DeploymentRow>,
}

/// The repository the Configure step deploys, from GitHub or from a pasted URL.
#[derive(Serialize)]
pub struct Source {
    pub name: String,
    pub full_name: Option<String>,
    pub clone_url: String,
    pub default_branch: String,
    pub private: bool,
}

#[derive(Serialize)]
pub struct VariableRow {
    pub id: i64,
    pub key: String,
    pub value: String,
    pub production: bool,
    pub preview: bool,
}

#[laravel::auth::page(home)]
pub async fn index() -> laravel::Result<Page> {
    let projects = Project::query().latest(Project::updated_at).get().await?;
    let mut cards = Vec::with_capacity(projects.len());

    for project in projects {
        let latest = Deployment::query()
            .filter(Deployment::project_id.eq(project.id))
            .latest(Deployment::id)
            .first()
            .await?;
        let production = project.live_deployment().await?;

        cards.push(ProjectCard {
            url: project.url(),
            production: production
                .as_ref()
                .map(|deployment| DeploymentRow::new(deployment, &project)),
            latest: latest
                .as_ref()
                .map(|deployment| DeploymentRow::new(deployment, &project)),
            project,
        });
    }

    Ok(inertia::render("Projects/Index", props! { projects => cards }))
}

/// The New Project flow: the Import step lists the repositories the GitHub App can reach,
/// and picking one (or pasting a public URL) moves on to the Configure step.
pub async fn create(
    Query(query): Query<NewProjectQuery>,
    github: Section<GitHub>,
    platform: Section<Platform>,
    Authenticated(mut user): Authenticated<User>,
) -> laravel::Result<Page> {
    if let Some(full_name) = query.repo {
        let token = github::token(&mut user, &github).await?;
        let repository = github::repository(&token, &full_name).await?;
        let detected = github::detect_framework(&token, &repository.full_name, &repository.default_branch, None)
            .await
            .unwrap_or_default();

        return configure(&platform, source_from(repository), detected).await;
    }

    if let Some(url) = query.url {
        let name = url
            .trim_end_matches('/')
            .trim_end_matches(".git")
            .rsplit('/')
            .next()
            .unwrap_or("project")
            .to_owned();

        let source = Source {
            name,
            full_name: None,
            clone_url: url,
            default_branch: "main".to_owned(),
            private: false,
        };

        return configure(&platform, source, Detection::default()).await;
    }

    let (installations, repositories, error) = match import(&mut user, &github, query.installation).await {
        Ok((installations, repositories)) => (installations, repositories, None),
        Err(error) => (Vec::new(), Vec::new(), Some(error.to_string())),
    };

    Ok(inertia::render(
        "Projects/Import",
        props! {
            installation => query.installation.or(installations.first().map(|installation| installation.id)),
            installations,
            repositories,
            install_url => github.install_url(),
            error,
        },
    ))
}

async fn import(
    user: &mut User,
    github: &GitHub,
    installation: Option<u64>,
) -> laravel::Result<(Vec<Installation>, Vec<Repository>)> {
    let token = github::token(user, github).await?;
    let installations = github::installations(&token).await?;

    let selected = installation
        .filter(|id| installations.iter().any(|installation| installation.id == *id))
        .or(installations.first().map(|installation| installation.id));

    let repositories = match selected {
        Some(id) => github::repositories(&token, id).await?,
        None => Vec::new(),
    };

    Ok((installations, repositories))
}

async fn configure(platform: &Platform, source: Source, detection: Detection) -> laravel::Result<Page> {
    let detected = detection.framework;
    let package_manager = detection.package_manager.map(PackageManager::name);
    let slug = available_slug(&source.name).await?;
    let presets: Vec<Preset> = Framework::ALL.into_iter().map(Framework::preset).collect();

    Ok(inertia::render(
        "Projects/Configure",
        props! {
            source,
            detected,
            package_manager,
            presets,
            slug,
            domain => format!("{}{}", platform.domain, match platform.port { 80 | 443 => String::new(), port => format!(":{port}") }),
        },
    ))
}

fn source_from(repository: Repository) -> Source {
    Source {
        name: repository.name,
        full_name: Some(repository.full_name),
        clone_url: repository.clone_url,
        default_branch: repository.default_branch,
        private: repository.private,
    }
}

/// A subdomain-safe slug from the repository name, numbered when it is already taken.
async fn available_slug(name: &str) -> laravel::Result<String> {
    let mut base = String::new();

    for character in name.to_lowercase().chars() {
        if character.is_ascii_alphanumeric() {
            base.push(character);
        } else if !base.is_empty() && !base.ends_with('-') {
            base.push('-');
        }
    }

    let base: String = base.trim_end_matches('-').chars().take(36).collect();
    let base = if base.is_empty() {
        "project".to_owned()
    } else {
        base.trim_end_matches('-').to_owned()
    };

    let mut slug = base.clone();
    let mut number = 2;

    while Project::first_where(Project::slug.eq(&slug)).await?.is_some() {
        slug = format!("{base}-{number}");
        number += 1;
    }

    Ok(slug)
}

pub async fn store(user: Authenticated<User>, Valid(input): Valid<NewProject>) -> laravel::Result<Redirect> {
    let project = create!(Project {
        user_id: user.id,
        name: &input.name,
        slug: &input.slug,
        repo_url: &input.repo_url,
        github_repo: input.github_repo.clone(),
        branch: &input.branch,
        description: input.description.clone(),
        framework: input.framework.clone(),
        root_directory: input.root_directory.clone(),
        build_command: input.build_command.clone(),
        output_directory: input.output_directory.clone(),
    })
    .await?;

    save_variables(&project, input.environment.unwrap_or_default()).await?;

    let deployment = queue_deployment(&project, &project.branch).await?;

    Ok(redirect!(project_deployments::show, (&project, &deployment)))
}

/// Saves variables by key, replacing the value and targets of a key that already exists.
pub async fn save_variables(project: &Project, variables: Vec<Variable>) -> laravel::Result<()> {
    for variable in variables {
        let production = variable.production.unwrap_or(true);
        let preview = variable.preview.unwrap_or(true);

        let existing = EnvironmentVariable::first_where(
            EnvironmentVariable::project_id.eq(project.id) & EnvironmentVariable::key.eq(&variable.key),
        )
        .await?;

        match existing {
            Some(mut existing) => {
                update!(existing {
                    value: &variable.value,
                    production,
                    preview
                })
                .await?;
            }
            None => {
                create!(EnvironmentVariable {
                    project,
                    key: &variable.key,
                    value: &variable.value,
                    production,
                    preview,
                })
                .await?;
            }
        }
    }

    Ok(())
}

pub async fn show(project: Project) -> laravel::Result<Page> {
    let deployments = Deployment::query()
        .filter(Deployment::project_id.eq(project.id))
        .latest(Deployment::id)
        .limit(20)
        .get()
        .await?;

    let production = project
        .live_deployment()
        .await?
        .map(|deployment| DeploymentRow::new(&deployment, &project));

    let previews: Vec<DeploymentRow> = Deployment::query()
        .filter(
            Deployment::project_id.eq(project.id)
                & Deployment::environment.eq(DeploymentEnvironment::Preview)
                & Deployment::status.eq(DeploymentStatus::Running),
        )
        .latest(Deployment::id)
        .get()
        .await?
        .iter()
        .map(|deployment| DeploymentRow::new(deployment, &project))
        .collect();

    let rollback_target = project.rollback_target().await?.map(|deployment| deployment.id);
    let deployments: Vec<DeploymentRow> = deployments
        .iter()
        .map(|deployment| DeploymentRow::new(deployment, &project))
        .collect();

    Ok(inertia::render(
        "Projects/Show",
        props! { url => project.url(), rollback_target, project, production, previews, deployments },
    ))
}

pub async fn edit(user: Authenticated<User>, project: Project) -> laravel::Result<Page> {
    let variables: Vec<VariableRow> = EnvironmentVariable::query()
        .filter(EnvironmentVariable::project_id.eq(project.id))
        .order_by(EnvironmentVariable::key)
        .get()
        .await?
        .into_iter()
        .map(|variable| VariableRow {
            id: variable.id,
            value: variable.value.to_string(),
            key: variable.key,
            production: variable.production,
            preview: variable.preview,
        })
        .collect();

    let presets: Vec<Preset> = Framework::ALL.into_iter().map(Framework::preset).collect();
    let owner = match project.user_id {
        Some(id) => User::find(id).await?.and_then(|owner| owner.github_login),
        None => None,
    };
    let is_owner = project.user_id == Some(user.id);
    let webhook_url = format!(
        "{}/api/webhooks/github",
        laravel::config().app.url.trim_end_matches('/')
    );

    Ok(inertia::render(
        "Projects/Edit",
        props! {
            url => project.url(),
            has_deploy_hook => project.deploy_hook.is_some(),
            owner,
            is_owner,
            project,
            variables,
            presets,
            webhook_url,
        },
    ))
}

pub async fn update(mut project: Project, Valid(input): Valid<ProjectSettings>) -> laravel::Result<Redirect> {
    update!(project { ..input }).await?;

    Ok(redirect!(edit, &project).with("status", "Settings saved. Redeploy to apply them."))
}

pub async fn destroy(project: Project, platform: Section<Platform>) -> laravel::Result<Redirect> {
    if let Err(error) = take_down(&platform, &project, None).await {
        tracing::warn!(project = %project.slug, %error, "could not tear down showcase");
    }
    if let Some(database) = &project.database
        && let Err(error) = app_database::drop(&platform, database).await
    {
        tracing::warn!(project = %project.slug, %error, "could not drop the project's database");
    }

    project.delete().await?;

    Ok(redirect!(index).with("status", "Project deleted."))
}

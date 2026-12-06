use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::config::services::Platform;
use crate::models::{Deployment, DeploymentEnvironment, DeploymentStatus, EnvironmentVariable, User};

#[model(route_key = "slug")]
pub struct Project {
    pub id: i64,
    pub user_id: Option<u64>,
    pub name: String,
    pub slug: String,
    pub repo_url: String,
    /// `owner/name` for repositories imported from GitHub, matched against push webhooks.
    pub github_repo: Option<String>,
    /// The production branch; pushes to any other branch become preview deployments.
    #[default]
    pub branch: String,
    pub description: Option<String>,
    /// A framework preset chosen by hand, overriding detection.
    pub framework: Option<String>,
    pub root_directory: Option<String>,
    pub build_command: Option<String>,
    pub output_directory: Option<String>,
    /// Whether the public showcase page lists this project once it is live.
    #[default]
    pub listed: bool,
    /// SHA-256 of the secret in the project's deploy hook URL; the URL itself is shown once.
    #[serde(skip)]
    pub deploy_hook: Option<String>,
    /// The project's own Postgres database (and user) in the shared apps database, if it has one.
    pub database: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[has_many]
    pub deployments: HasMany<Deployment>,
    #[has_many]
    pub environment_variables: HasMany<EnvironmentVariable>,
}

impl Project {
    pub fn url(&self) -> String {
        laravel::config().section::<Platform>().url_for(&self.slug)
    }

    pub async fn live_deployment(&self) -> laravel::Result<Option<Deployment>> {
        Deployment::query()
            .filter(
                Deployment::project_id.eq(self.id)
                    & Deployment::environment.eq(DeploymentEnvironment::Production)
                    & Deployment::status.eq(DeploymentStatus::Running),
            )
            .latest(Deployment::id)
            .first()
            .await
    }

    /// The production deployment replaced most recently, whose image is kept so the site can go
    /// back to it without a build.
    pub async fn rollback_target(&self) -> laravel::Result<Option<Deployment>> {
        Deployment::query()
            .filter(
                Deployment::project_id.eq(self.id)
                    & Deployment::environment.eq(DeploymentEnvironment::Production)
                    & Deployment::status.eq(DeploymentStatus::Superseded)
                    & Deployment::container_name.is_not_null(),
            )
            .latest(Deployment::id)
            .first()
            .await
    }

    pub fn environment_for(&self, branch: &str) -> DeploymentEnvironment {
        if branch == self.branch {
            DeploymentEnvironment::Production
        } else {
            DeploymentEnvironment::Preview
        }
    }
}

#[factory(Project)]
pub struct ProjectFactory;

impl ProjectFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Project> {
        let slug = fake.unique().slug();

        create!(Project {
            name: fake.sentence(),
            repo_url: format!("https://github.com/example/{slug}"),
            slug,
        })
    }
}

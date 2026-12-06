use laravel::crypt::Encrypted;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{DeploymentEnvironment, Project};

#[model]
pub struct EnvironmentVariable {
    pub id: i64,
    pub project_id: i64,
    pub key: String,
    #[serde(skip)]
    pub value: Encrypted<String>,
    #[default]
    pub production: bool,
    #[default]
    pub preview: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub project: BelongsTo<Project>,
}

impl EnvironmentVariable {
    pub fn applies_to(&self, environment: DeploymentEnvironment) -> bool {
        match environment {
            DeploymentEnvironment::Production => self.production,
            DeploymentEnvironment::Preview => self.preview,
        }
    }
}

#[factory(EnvironmentVariable)]
pub struct EnvironmentVariableFactory;

impl EnvironmentVariableFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<EnvironmentVariable> {
        create!(EnvironmentVariable {
            project: Project::factory(),
            key: fake.unique().word().to_uppercase(),
            value: fake.word(),
            production: true,
            preview: true,
        })
    }
}

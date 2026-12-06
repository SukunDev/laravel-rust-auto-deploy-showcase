use laravel::auth::social::Provider;
use laravel::auth::{Authenticatable, RememberToken};
use laravel::crypt::Encrypted;
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: Option<PasswordHash>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub provider: Option<Provider>,
    pub provider_id: Option<String>,
    pub github_login: Option<String>,
    pub avatar_url: Option<String>,
    #[serde(skip)]
    pub github_token: Option<Encrypted<GitHubToken>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A GitHub App user-to-server token. It expires after eight hours, so it is
/// refreshed with `refresh` before deploys that run long after the user logged in.
#[derive(Clone, Debug, Serialize, Deserialize, db::Json)]
pub struct GitHubToken {
    pub access: String,
    pub refresh: Option<String>,
    pub expires_at: Option<Timestamp>,
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        let login = fake.unique().slug();
        let token = GitHubToken {
            access: "ghu_test".to_owned(),
            refresh: None,
            expires_at: None,
        };

        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
            provider: Provider::GITHUB,
            provider_id: fake.uuid().to_string(),
            github_token: token,
            github_login: login,
        })
    }
}

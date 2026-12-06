use laravel::auth::Auth;
use laravel::config::Section;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;

use crate::config::services::GitHub;
use crate::models::User;

#[laravel::auth::page(login)]
pub async fn create(github: Section<GitHub>) -> Page {
    inertia::render(
        "Auth/Login",
        props! { configured => github.client_id.is_some() && github.client_secret.is_some() },
    )
}

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;

    inertia.clear_history();

    Ok(redirect!(create))
}

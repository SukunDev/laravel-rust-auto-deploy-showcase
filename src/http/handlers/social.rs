use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::config::Section;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::config::services::GitHub;
use crate::http::handlers::{projects, sessions};
use crate::models::{GitHubToken, User};

pub async fn redirect() -> laravel::Result<Redirect> {
    social::redirect(Provider::GITHUB)
}

/// Signs in an allowed GitHub user and keeps their token, which imports repositories
/// and clones private ones. Only usernames in `ADMIN_GITHUB_USERS` get in.
pub async fn callback(auth: Auth<User>, github: Section<GitHub>) -> laravel::Result<Redirect> {
    let profile = match social::user(Provider::GITHUB).await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => return Ok(redirect!(sessions::create)),
        Err(error) => return Err(error.into()),
    };

    let login = profile
        .nickname
        .clone()
        .or_else(|| profile.raw["login"].as_str().map(str::to_owned))
        .unwrap_or_default();

    if !github.allows(&login) {
        return Ok(redirect!(sessions::create).with(
            "status",
            format!("GitHub account @{login} has no access to this dashboard."),
        ));
    }

    let token = GitHubToken {
        access: profile.token.access.clone(),
        refresh: profile.token.refresh.clone(),
        expires_at: profile.token.expires_at,
    };

    let existing = User::first_where(User::provider.eq(&profile.provider) & User::provider_id.eq(&profile.id)).await?;

    let user = match existing {
        Some(mut user) => {
            update!(user {
                github_login: &login,
                avatar_url: profile.avatar.clone(),
                github_token: token,
            })
            .await?;

            user
        }
        None => {
            // GitHub only shares an address the user made public or granted, so fall back to their noreply one...
            let email = profile
                .verified_email()
                .map(str::to_owned)
                .unwrap_or_else(|| format!("{}+{login}@users.noreply.github.com", profile.id));

            create!(User {
                name: profile.name.as_deref().unwrap_or(&login),
                email,
                email_verified_at: laravel::now(),
                provider: &profile.provider,
                provider_id: &profile.id,
                github_login: &login,
                avatar_url: profile.avatar.clone(),
                github_token: token,
            })
            .await?
        }
    };

    auth.login(&user).remember(true).await?;

    Ok(Redirect::intended(projects::index, ()))
}

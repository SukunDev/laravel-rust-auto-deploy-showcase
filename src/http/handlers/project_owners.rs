use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{Project, User};

/// Makes the signed-in admin the project's owner, whose GitHub access clones its repository.
/// For when the previous owner left or lost access to a private repository.
pub async fn update(user: Authenticated<User>, mut project: Project) -> laravel::Result<Redirect> {
    if user.github_token.is_none() {
        return Ok(Redirect::back().with("status", "Sign in with GitHub first so your access can be used."));
    }

    update!(project { user_id: Some(user.id) }).await?;

    Ok(Redirect::back().with(
        "status",
        "The repository is now read with your GitHub access. Make sure the GitHub App is installed on it.",
    ))
}

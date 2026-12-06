use app::models::User;
use laravel::auth::social::{self, Provider};
use laravel::testing::prelude::*;

#[laravel::test]
async fn an_allowed_github_user_logs_in_and_keeps_their_token(app: Application) -> laravel::Result<()> {
    let _social = social::fake().with(
        Provider::GITHUB,
        social::User::fake("4242")
            .name("octocat")
            .raw(json!({ "login": "octocat" }))
            .verified_email("octocat@example.com"),
    );

    let response = app.get("/auth/github/callback").await;
    response.assert_redirect_to("/admin/projects");

    let user = User::first_where(User::provider_id.eq("4242"))
        .await?
        .expect("user was created");
    assert_eq!(user.github_login.as_deref(), Some("octocat"));
    assert!(user.github_token.is_some());

    app.get("/admin/projects")
        .with_cookies_from(&response)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn other_github_users_are_turned_away(app: Application) -> laravel::Result<()> {
    let _social = social::fake().with(
        Provider::GITHUB,
        social::User::fake("99")
            .raw(json!({ "login": "stranger" }))
            .verified_email("stranger@example.com"),
    );

    app.get("/auth/github/callback")
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    assert!(User::first_where(User::provider_id.eq("99")).await?.is_none());

    Ok(())
}

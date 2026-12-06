use app::models::{Project, User};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

#[laravel::test]
async fn another_admin_takes_over_a_repository_with_their_own_access(app: Application) -> laravel::Result<()> {
    let creator = create!(User::factory() { github_login: "lama" }).await?;
    let admin = create!(User::factory() { github_login: "baru" }).await?;
    let project = create!(Project::factory() { user_id: creator.id, github_repo: "studio/kopi" }).await?;

    app.get(format!("/admin/projects/{}/edit", project.slug))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("owner", "lama")
        .equals("is_owner", false);

    app.put(format!("/admin/projects/{}/owner", project.slug))
        .acting_as(&admin)
        .await
        .assert_redirect()
        .assert_session_has(
            "status",
            "The repository is now read with your GitHub access. Make sure the GitHub App is installed on it.",
        );

    assert_eq!(Project::find_or_fail(project.id).await?.user_id, Some(admin.id));
    app.get(format!("/admin/projects/{}/edit", project.slug))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("owner", "baru")
        .equals("is_owner", true);

    Ok(())
}

#[laravel::test]
async fn an_admin_without_github_access_cannot_take_over(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let mut admin = User::factory().create().await?;
    update!(admin { github_token: None }).await?;
    let project = create!(Project::factory() { user_id: creator.id }).await?;

    app.put(format!("/admin/projects/{}/owner", project.slug))
        .acting_as(&admin)
        .await
        .assert_session_has("status", "Sign in with GitHub first so your access can be used.");

    assert_eq!(Project::find_or_fail(project.id).await?.user_id, Some(creator.id));

    Ok(())
}

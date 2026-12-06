use std::sync::{Arc, Mutex};

use app::models::{Deployment, Project, User};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_deploy_hook_deploys_production_until_it_is_revoked(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let user = User::factory().create().await?;
    let project = create!(Project::factory() { slug: "kopi-hook", branch: "main" }).await?;

    let url = Arc::new(Mutex::new(String::new()));
    let seen = url.clone();
    app.post("/admin/projects/kopi-hook/deploy-hook")
        .acting_as(&user)
        .await
        .assert_redirect()
        .assert_session_where("deploy_hook", move |hook: String| {
            *seen.lock().unwrap() = hook.clone();
            hook.contains("/api/deploy-hooks/")
        });
    let path = url
        .lock()
        .unwrap()
        .split_once("/api/")
        .map(|(_, path)| format!("/api/{path}"))
        .unwrap();

    let stored = Project::find_or_fail(project.id)
        .await?
        .deploy_hook
        .expect("hook is stored");
    assert!(!path.contains(&stored), "only a hash of the secret is stored");

    app.get("/admin/projects/kopi-hook/edit")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("has_deploy_hook", true)
        .missing("project.deploy_hook");

    app.post(&path)
        .await
        .assert_ok()
        .assert_json_path("project", "kopi-hook")
        .assert_json_path("branch", "main");
    let deployment = Deployment::query().first().await?.expect("a deployment was queued");
    assert_eq!(deployment.branch, "main");

    app.post("/api/deploy-hooks/salah").await.assert_not_found();

    app.delete("/admin/projects/kopi-hook/deploy-hook")
        .acting_as(&user)
        .await
        .assert_redirect();
    app.post(&path).await.assert_not_found();
    assert_eq!(Deployment::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn only_admins_create_deploy_hooks(app: Application) -> laravel::Result<()> {
    create!(Project::factory() { slug: "kopi-tamu" }).await?;

    app.post("/admin/projects/kopi-tamu/deploy-hook")
        .await
        .assert_redirect_to("/login");
    assert!(Project::query().first().await?.unwrap().deploy_hook.is_none());

    Ok(())
}

use app::jobs::DeployProject;
use app::models::{Deployment, DeploymentEnvironment, DeploymentStatus, Project};
use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client;
use laravel::model::create;
use laravel::process;
use laravel::queue;
use laravel::testing::prelude::*;
use sha2::Sha256;

fn sign(payload: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(b"webhook-secret").unwrap();
    mac.update(payload.as_bytes());

    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

fn push(branch: &str, deleted: bool) -> String {
    json!({
        "ref": format!("refs/heads/{branch}"),
        "deleted": deleted,
        "repository": { "full_name": "octocat/kopi-senja" },
    })
    .to_string()
}

#[laravel::test]
async fn pushes_deploy_production_and_previews(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    create!(Project::factory() { slug: "kopi-senja", github_repo: "octocat/kopi-senja" }).await?;

    for branch in ["main", "fitur/menu"] {
        let payload = push(branch, false);

        app.post("/api/webhooks/github")
            .header("content-type", "application/json")
            .header("x-github-event", "push")
            .header("x-hub-signature-256", sign(&payload))
            .body(payload)
            .await
            .assert_ok();
    }

    queue.assert_pushed_where::<DeployProject>(|job| {
        job.deployment.branch == "main" && job.deployment.environment == DeploymentEnvironment::Production
    });
    queue.assert_pushed_where::<DeployProject>(|job| {
        job.deployment.branch == "fitur/menu" && job.deployment.environment == DeploymentEnvironment::Preview
    });

    Ok(())
}

#[laravel::test]
async fn unsigned_deliveries_are_rejected(app: Application) {
    let queue = queue::fake();

    app.post("/api/webhooks/github")
        .header("content-type", "application/json")
        .header("x-github-event", "push")
        .header("x-hub-signature-256", "sha256=00")
        .body(push("main", false))
        .await
        .assert_status(401);

    queue.assert_nothing_pushed();
}

#[laravel::test]
async fn deleting_a_branch_takes_its_preview_down(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "kopi-senja", github_repo: "octocat/kopi-senja" }).await?;
    let preview = create!(Deployment::factory() {
        project: &project,
        branch: "fitur/menu",
        environment: DeploymentEnvironment::Preview,
        status: DeploymentStatus::Running,
    })
    .await?;

    let http = client::fake();
    let processes = process::fake().with(
        "docker ps *",
        format!(
            "app-kopi-senja-1 kopi-senja\napp-fitur-menu--kopi-senja-{0} fitur-menu--kopi-senja\n",
            preview.id
        ),
    );
    let payload = push("fitur/menu", true);

    app.post("/api/webhooks/github")
        .header("content-type", "application/json")
        .header("x-github-event", "push")
        .header("x-hub-signature-256", sign(&payload))
        .body(payload)
        .await
        .assert_ok();

    processes.assert_ran(&format!("docker rm --force app-fitur-menu--kopi-senja-{}", preview.id));
    processes.assert_not_ran("docker rm --force app-kopi-senja-1");
    http.assert_sent(|request| request.url().ends_with("/id/showcase-fitur-menu--kopi-senja"));

    let preview = Deployment::find_or_fail(preview.id).await?;
    assert_eq!(preview.status, DeploymentStatus::Superseded);

    Ok(())
}

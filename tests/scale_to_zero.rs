use app::config::services::Platform;
use app::models::{Deployment, DeploymentStatus, Project, User};
use app::services::scale_to_zero;
use laravel::http::client;
use laravel::model::create;
use laravel::process;
use laravel::testing::prelude::*;

const IMAGE_CONFIG: &str = r#"{"Labels":{"autodeploy.port":"80"}}"#;

fn app_that_sleeps() -> Application {
    app::testing::configure()
        .with_env("SCALE_TO_ZERO_MINUTES", "30")
        .with_env("WAKE_UPSTREAM", "host.docker.internal:8000")
        .create()
}

async fn running(slug: &str) -> laravel::Result<(Project, Deployment)> {
    let project = create!(Project::factory() { slug }).await?;
    let deployment = create!(Deployment::factory() {
        project: &project,
        status: DeploymentStatus::Running,
        container_name: format!("app-{slug}"),
        finished_at: laravel::now().timestamp(),
    })
    .await?;

    Ok((project, deployment))
}

#[laravel::test]
async fn showcases_keep_running_when_scale_to_zero_is_off(app: Application) -> laravel::Result<()> {
    running("kopi").await?;
    let processes = process::fake();
    app.travel(1.day());

    let config = laravel::config();
    assert!(
        scale_to_zero::sleep_idle(config.section::<Platform>())
            .await?
            .is_empty()
    );
    processes.assert_nothing_ran();

    Ok(())
}

#[laravel::test(app = app_that_sleeps)]
async fn only_showcases_nobody_visited_go_to_sleep(app: Application) -> laravel::Result<()> {
    let (_, sepi) = running("sepi").await?;
    running("ramai").await?;
    let http = client::fake();
    let processes = process::fake();

    app.travel(31.minutes());
    scale_to_zero::mark_visited("ramai", laravel::now().timestamp()).await?;
    let config = laravel::config();
    let slept = scale_to_zero::sleep_idle(config.section::<Platform>()).await?;

    assert_eq!(slept, vec!["sepi".to_owned()]);
    processes.assert_ran("docker stop app-sepi");
    processes.assert_not_ran("docker stop app-ramai");
    http.assert_sent(|request| {
        request.data()["match"][0]["host"][0] == "sepi.localhost"
            && request.data()["handle"][0]["uri"] == format!("/wake/{}", sepi.id)
            && request.data()["handle"][1]["upstreams"][0]["dial"] == "host.docker.internal:8000"
    });
    assert!(Deployment::find_or_fail(sepi.id).await?.asleep_at.is_some());

    let user = User::factory().create().await?;
    app.get("/admin/projects/sepi")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("production.asleep", true);

    Ok(())
}

#[laravel::test(app = app_that_sleeps)]
async fn a_visit_wakes_a_sleeping_showcase(app: Application) -> laravel::Result<()> {
    let (_, deployment) = running("sepi").await?;
    let http = client::fake().with(
        "*/id/showcase-sepi",
        json!({ "handle": [{ "handler": "rewrite", "uri": format!("/wake/{}", deployment.id) }] }),
    );
    let processes = process::fake().with("docker image inspect *", IMAGE_CONFIG);
    app.travel(31.minutes());
    let config = laravel::config();
    scale_to_zero::sleep_idle(config.section::<Platform>()).await?;

    app.get(format!("/wake/{}", deployment.id))
        .await
        .assert_status(404)
        .assert_see("no longer available");
    processes.assert_not_ran("docker start app-sepi");

    app.get(format!("/wake/{}", deployment.id))
        .header(scale_to_zero::WAKE_HEADER, scale_to_zero::wake_secret())
        .await
        .assert_status(503)
        .assert_header("retry-after", "30")
        .assert_see("Starting the demo");

    processes.assert_ran("docker start app-sepi");
    http.assert_sent(|request| request.data()["handle"][0]["upstreams"][0]["dial"] == "app-sepi:80");
    assert!(Deployment::find_or_fail(deployment.id).await?.asleep_at.is_none());

    app.get(format!("/wake/{}", deployment.id))
        .header(scale_to_zero::WAKE_HEADER, scale_to_zero::wake_secret())
        .await
        .assert_status(503);
    assert_eq!(
        processes
            .ran()
            .iter()
            .filter(|process| process.command().starts_with("docker start"))
            .count(),
        1,
        "an awake showcase is not started again"
    );

    Ok(())
}

#[laravel::test]
async fn a_replaced_deployment_cannot_be_woken(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "lama" }).await?;
    let old = create!(Deployment::factory() { project: &project, status: DeploymentStatus::Superseded }).await?;
    let processes = process::fake();

    app.get(format!("/wake/{}", old.id))
        .header(scale_to_zero::WAKE_HEADER, scale_to_zero::wake_secret())
        .await
        .assert_status(404)
        .assert_see("no longer available");
    processes.assert_nothing_ran();

    Ok(())
}

#[laravel::test(app = app_that_sleeps)]
async fn one_showcase_failing_to_stop_does_not_keep_the_others_awake(app: Application) -> laravel::Result<()> {
    running("rusak").await?;
    running("sepi").await?;
    let _http = client::fake();
    let _processes = process::fake().with("docker stop app-rusak", process::result().exit_code(1));

    app.travel(31.minutes());
    let config = laravel::config();
    let slept = scale_to_zero::sleep_idle(config.section::<Platform>()).await?;

    assert_eq!(slept, vec!["sepi".to_owned()]);

    Ok(())
}

#[laravel::test(app = app_that_sleeps)]
async fn a_wake_never_undoes_a_deploy_that_replaced_the_sleeping_version(app: Application) -> laravel::Result<()> {
    let (_, deployment) = running("sepi").await?;
    let _http = client::fake().with(
        "*/id/showcase-sepi",
        json!({ "handle": [{ "handler": "reverse_proxy", "upstreams": [{ "dial": "app-sepi-baru:80" }] }] }),
    );
    let processes = process::fake().with("docker image inspect *", IMAGE_CONFIG);
    app.travel(31.minutes());
    let config = laravel::config();
    scale_to_zero::sleep_idle(config.section::<Platform>()).await?;

    app.get(format!("/wake/{}", deployment.id))
        .header(scale_to_zero::WAKE_HEADER, scale_to_zero::wake_secret())
        .await
        .assert_status(503);

    processes.assert_not_ran("docker start app-sepi");

    Ok(())
}

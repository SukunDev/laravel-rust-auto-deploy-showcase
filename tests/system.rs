use app::models::User;
use laravel::process;
use laravel::testing::prelude::*;

const LISTED: &str = concat!(
    r#"{"Names":"app-kopi-24","State":"running","Status":"Up 3 hours","Labels":"org.opencontainers.image.title=Caddy,autodeploy.host=kopi,autodeploy.port=80,autodeploy.project=2"}"#,
    "\n",
    r#"{"Names":"app-sepi-9","State":"exited","Status":"Exited (0) 5 minutes ago","Labels":"autodeploy.host=sepi,autodeploy.project=3"}"#,
    "\n",
);

#[laravel::test]
async fn the_system_page_shows_containers_and_disk(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let _processes = process::fake()
        .with("docker ps *", LISTED)
        .with(
            "docker stats *",
            r#"{"Name":"app-kopi-24","MemUsage":"32.01MiB / 512MiB","CPUPerc":"0.15%"}"#,
        )
        .with(
            "docker system df *",
            r#"{"Type":"Build Cache","TotalCount":"259","Size":"12.06GB","Reclaimable":"7.25GB"}"#,
        )
        .with(
            "df *",
            "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 1000 250 750 25% /\n",
        );

    app.get("/admin/system")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("System/Index")
        .equals("containers.0.host", "kopi")
        .equals("containers.0.memory", "32.01MiB / 512MiB")
        .equals("containers.1.state", "exited")
        .equals("containers.1.memory", serde_json::Value::Null)
        .equals("docker_disk.0.kind", "Build Cache")
        .equals("docker_disk.0.reclaimable", "7.25GB")
        .equals("host_disk.free_bytes", 750 * 1024)
        .equals("databases", 0);

    Ok(())
}

#[laravel::test]
async fn docker_being_down_still_shows_the_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let _processes = process::fake().with("docker *", process::result().exit_code(1));

    app.get("/admin/system")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("containers", serde_json::Value::Null)
        .equals("docker_disk", serde_json::Value::Null);

    Ok(())
}

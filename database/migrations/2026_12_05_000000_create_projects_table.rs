use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("projects", |table| {
            table.id();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("name");
            table.string("slug").unique();
            table.string("repo_url");
            table.string("github_repo").nullable().index();
            table.string("branch").default("main");
            table.text("description").nullable();
            table.string("framework").nullable();
            table.string("root_directory").nullable();
            table.string("build_command").nullable();
            table.string("output_directory").nullable();
            table.boolean("listed").default(true);
            table.string("deploy_hook").nullable().unique();
            table.string("database").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("deployments", |table| {
            table.id();
            table.foreign_id("project_id").constrained().cascade_on_delete();
            table.string("environment").default("production");
            table.string("branch").default("main");
            table.string("status").default("queued");
            table.string("framework").nullable();
            table.string("commit_sha").nullable();
            table.text("commit_message").nullable();
            table.string("container_name").nullable();
            table.string("screenshot").nullable();
            table.foreign_id("rollback_of").nullable().references("deployments").null_on_delete();
            table.long_text("log").default("");
            table.text("error").nullable();
            table.timestamp("started_at").nullable();
            table.timestamp("finished_at").nullable();
            table.timestamp("asleep_at").nullable();
            table.timestamps();

            table.index(["project_id", "status"]);
            table.index(["project_id", "environment", "branch"]);
        })
        .await?;

    tx.schema()
        .create("environment_variables", |table| {
            table.id();
            table.foreign_id("project_id").constrained().cascade_on_delete();
            table.string("key");
            table.text("value");
            table.boolean("production").default(true);
            table.boolean("preview").default(true);
            table.timestamps();

            table.unique(["project_id", "key"]);
        })
        .await
}

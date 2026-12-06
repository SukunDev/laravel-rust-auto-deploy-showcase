use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::head::{Head, Robots};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{
    deployment_rollbacks, home, project_databases, project_deploy_hooks, project_deployments,
    project_environment_variables, project_owners, projects, robots, sessions, sitemaps, social, system, wakes,
};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/sitemap.xml", sitemaps::show);
    route.get("/robots.txt", robots::show);
    route.get("/wake/{deployment}", wakes::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", sessions::create);
        route.get("/auth/github/redirect", social::redirect);
        route.get("/auth/github/callback", social::callback);
    });

    route.middleware(Authenticate).group(|route| {
        route.delete("/logout", sessions::destroy);

        route
            .with_head(Head::new().robots(Robots::None))
            .prefix("/admin")
            .scope_bindings()
            .group(|route| {
                route.get("/", async || Redirect::to("/admin/projects"));

                route.put("/projects/{project}/owner", project_owners::update);
                route.post("/projects/{project}/deploy-hook", project_deploy_hooks::store);
                route.post("/projects/{project}/database", project_databases::store);
                route.delete("/projects/{project}/database", project_databases::destroy);
                route.delete("/projects/{project}/deploy-hook", project_deploy_hooks::destroy);

                route.get("/system", system::index);

                route.get("/projects", projects::index);
                route.get("/projects/create", projects::create);
                route.post("/projects", projects::store);
                route.get("/projects/{project}", projects::show);
                route.get("/projects/{project}/edit", projects::edit);
                route.put("/projects/{project}", projects::update);
                route.delete("/projects/{project}", projects::destroy);

                route.post("/projects/{project}/deployments", project_deployments::store);
                route.post(
                    "/projects/{project}/deployments/{deployment}/rollback",
                    deployment_rollbacks::store,
                );
                route.get(
                    "/projects/{project}/deployments/{deployment}",
                    project_deployments::show,
                );

                route.post(
                    "/projects/{project}/environment-variables",
                    project_environment_variables::store,
                );
                route.delete(
                    "/projects/{project}/environment-variables/{environment_variable}",
                    project_environment_variables::destroy,
                );
            });
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}

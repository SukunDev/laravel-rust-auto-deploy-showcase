use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{deploy_hooks, webhooks};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.post("/webhooks/github", webhooks::github);
    route
        .post("/deploy-hooks/{token}", deploy_hooks::store)
        .middleware(Throttle::per_minute(10).bucket("deploy-hooks"));

    route.fallback(async || laravel::abort(404));
}

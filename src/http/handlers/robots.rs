use laravel::prelude::*;

pub async fn show() -> Response {
    format!(
        "User-agent: *\nDisallow: /admin\nDisallow: /wake/\n\nSitemap: {}\n",
        laravel::url::to("/sitemap.xml")
    )
    .with_header("content-type", "text/plain; charset=utf-8")
}

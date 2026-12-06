use laravel::prelude::*;

/// The public pages search engines should know about. Showcases live on their own subdomains,
/// which are separate sites to a crawler.
pub async fn show() -> Response {
    let urls: String = ["/"]
        .into_iter()
        .map(|path| format!("  <url><loc>{}</loc></url>\n", laravel::url::to(path)))
        .collect();

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{urls}</urlset>\n"
    )
    .with_header("content-type", "application/xml")
}

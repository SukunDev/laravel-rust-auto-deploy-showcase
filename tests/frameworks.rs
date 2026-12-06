use std::collections::HashSet;

use app::services::frameworks::{self, Framework, NextOutput, PackageManager, dockerfile};
use serde_json::json;

fn files(names: &[&str]) -> HashSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn the_lockfile_picks_the_package_manager_before_the_declared_one() {
    let package = json!({ "packageManager": "pnpm@9.15.0" });

    assert_eq!(
        PackageManager::detect(&files(&["yarn.lock"]), Some(&package)),
        PackageManager::Yarn
    );
    assert_eq!(
        PackageManager::detect(&files(&[]), Some(&package)),
        PackageManager::Pnpm
    );
    assert_eq!(
        PackageManager::detect(&files(&["bun.lockb"]), None),
        PackageManager::Bun
    );
    assert_eq!(
        PackageManager::detect(&files(&["package-lock.json"]), None),
        PackageManager::Npm
    );
}

#[test]
fn only_the_manifests_are_copied_before_install_outside_a_workspace() {
    let package = json!({ "devDependencies": { "vite": "^6" } });
    let checkout = files(&["package.json", "yarn.lock", ".yarnrc.yml", "index.html", "src"]);

    let rendered = dockerfile(Framework::Vite, &checkout, Some(&package)).unwrap();

    assert!(rendered.contains("COPY package.json yarn.lock .yarnrc.yml ./\nRUN corepack enable yarn"));
    assert!(rendered.contains(r#"ARG BUILD_COMMAND="yarn run build""#));
}

#[test]
fn a_workspace_copies_every_member_before_install() {
    let package = json!({ "workspaces": ["packages/*"], "dependencies": { "next": "15" } });
    let checkout = files(&["package.json", "package-lock.json", "packages"]);

    let rendered = dockerfile(Framework::Next, &checkout, Some(&package)).unwrap();

    assert!(rendered.contains("COPY . .\nRUN if [ -f package-lock.json ]; then npm ci"));
}

#[test]
fn the_build_output_is_read_from_next_config() {
    let output = frameworks::next_output;

    assert_eq!(
        output("const nextConfig = {\n  output: 'standalone',\n};"),
        NextOutput::Standalone
    );
    assert_eq!(
        output(r#"export default { output: "standalone" }"#),
        NextOutput::Standalone
    );
    assert_eq!(
        output("const nextConfig: NextConfig = {\n  output  :  `standalone`\n};"),
        NextOutput::Standalone
    );
    assert_eq!(
        output("export default { output: 'export', images: { unoptimized: true } }"),
        NextOutput::Export
    );
    assert_eq!(
        output("const nextConfig = {\n  // output: 'standalone',\n};"),
        NextOutput::Server
    );
    assert_eq!(
        output("const nextConfig = {\n  /* output: 'export', */\n  reactStrictMode: true,\n};"),
        NextOutput::Server
    );
    assert_eq!(
        output("module.exports = { output: process.env.DOCKER ? 'standalone' : undefined }"),
        NextOutput::Server
    );
    assert_eq!(output("module.exports = {}"), NextOutput::Server);
}

#[test]
fn an_exported_next_app_is_served_as_plain_files() {
    let files = HashSet::from(["package.json".to_owned(), "package-lock.json".to_owned()]);
    let rendered = frameworks::next_dockerfile(NextOutput::Export, &files, None);

    assert!(rendered.contains("FROM caddy:2-alpine"));
    assert!(rendered.contains("ARG OUTPUT_DIR=out"));
    assert!(rendered.contains("try_files {path} {path}.html {path}/index.html"));
    assert!(!rendered.contains("node server.js") && !rendered.contains("{{"));
}

#[test]
fn a_standalone_next_app_runs_only_its_traced_server() {
    let files = HashSet::from(["package.json".to_owned(), "pnpm-lock.yaml".to_owned()]);
    let rendered = frameworks::next_dockerfile(NextOutput::Standalone, &files, None);

    assert!(rendered.contains("COPY package.json pnpm-lock.yaml ./"));
    assert!(rendered.contains(r#"ARG BUILD_COMMAND="pnpm run build""#));
    assert!(rendered.contains("COPY --from=build /app/.next/standalone ./"));
    assert!(rendered.contains(r#"CMD ["node", "server.js"]"#));
    assert!(!rendered.contains("{{"));
}

#[test]
fn a_laravel_rust_app_is_told_apart_from_its_vite_frontend() {
    let cargo = "[package]\nname = \"kasir\"\n\n[dependencies]\nlaravel-rust = \"0.2\"\n";
    let package = json!({ "devDependencies": { "vite": "^7" } });
    let checkout = files(&["Cargo.toml", "package.json", "vite.config.ts"]);

    assert_eq!(
        frameworks::detect(&checkout, Some(&package), Some(cargo)),
        Some(Framework::LaravelRust)
    );
    assert_eq!(
        frameworks::detect(
            &checkout,
            Some(&package),
            Some("[dependencies]\nlaravel-rust-ish = \"1\"\n")
        ),
        Some(Framework::Vite)
    );
    assert!(frameworks::uses_laravel_rust(
        "[dependencies]\nlaravel-rust.workspace = true\n"
    ));
    assert!(frameworks::uses_laravel_rust(
        "[dependencies.laravel-rust]\nversion = \"0.2\"\n"
    ));
}

#[test]
fn the_binary_is_named_after_the_package() {
    let name = frameworks::package_name;

    assert_eq!(
        name("[package]\nname = \"prototype_auto_deploy\"\nversion = \"0.1.0\"\n").as_deref(),
        Some("prototype_auto_deploy")
    );
    assert_eq!(
        name("[dependencies]\nname = \"x\"\n[package]\nversion = \"1\"\nname=\"kasir\"\n").as_deref(),
        Some("kasir")
    );
    assert_eq!(name("[package]\nname = \"a; rm -rf /\"\n"), None);
    assert_eq!(name("[dependencies]\nname = \"x\"\n"), None);
}

#[test]
fn an_api_only_laravel_rust_app_skips_the_frontend_build() {
    let rendered = frameworks::laravel_rust_dockerfile(
        "[package]\nname = \"api\"\n",
        &files(&["Cargo.toml", "src"]),
        None,
        "c0ffee",
    )
    .unwrap();

    assert!(rendered.contains("FROM busybox AS assets"));
    assert!(rendered.contains("ENV CARGO_BUILD_BUILD_DIR=/app/target/build"));
    assert!(rendered.contains("cargo build --release &&"));
    assert!(rendered.contains("id=autodeploy-target-c0ffee") && rendered.contains("id=autodeploy-registry-c0ffee"));
    assert!(!rendered.contains("node:") && !rendered.contains("{{"));
}

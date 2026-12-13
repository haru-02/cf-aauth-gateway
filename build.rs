use std::process::Command;

fn main() {
    for path in [
        "scripts/build-portfolio.mjs",
        "../../portfolio/src",
        "../../portfolio/public",
        "../../portfolio/vite.config.ts",
        "../../portfolio/index.html",
        "../../portfolio/package.json",
        "../../portfolio/package-lock.json",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let status = Command::new("node")
        .arg("scripts/build-portfolio.mjs")
        .status()
        .expect("Node is required to build the portfolio");
    assert!(
        status.success(),
        "Could not build portfolio assets and agent views"
    );
}

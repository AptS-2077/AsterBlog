fn main() {
    println!("cargo:rerun-if-changed=admin-panel/dist");
    assert!(
        std::path::Path::new("admin-panel/dist/index.html").is_file(),
        "Build admin assets first: cd admin-panel && bun install --frozen-lockfile && bun run build"
    );
}

fn main() {
    println!("cargo:rerun-if-changed=pack");
    #[cfg(windows)]
    {
        let v = std::env::var("CARGO_PKG_VERSION").unwrap();
        embed_resource::compile("pack/dino.rc", [format!("DINO_VERSION_N={},0", v.replace('.', ",")), format!("DINO_VERSION=\"{v}\"")]).manifest_required().unwrap();
    }
}

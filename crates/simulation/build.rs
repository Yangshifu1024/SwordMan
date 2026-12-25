fn main() {
    println!("cargo::rustc-check-cfg=cfg(headless)");
    println!("cargo::rustc-cfg=headless");
}

fn main() {
    // Windows 发布包在原生 Windows 构建机上生成。
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/admin.rc");
        println!("cargo:rerun-if-changed=assets/admin.ico");
        embed_resource::compile("assets/admin.rc", embed_resource::NONE)
            .manifest_required()
            .expect("无法嵌入管理中心图标");
    }
}

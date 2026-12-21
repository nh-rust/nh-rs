//! Embed the application icon in the Windows executable for Explorer and GPUI.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/nh-rs.rc");
        println!("cargo:rerun-if-changed=assets/nh-rs.ico");
        embed_resource::compile_for(
            "assets/nh-rs.rc",
            ["nh-rs"],
            embed_resource::ParamsIncludeDirs(["assets"]),
        )
        .manifest_required()
        .expect("failed to compile Windows application resources");
    }
}

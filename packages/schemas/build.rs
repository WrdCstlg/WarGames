use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=flatbuffers/common.fbs");
    println!("cargo:rerun-if-changed=flatbuffers/state_delta.fbs");
    println!("cargo:rerun-if-changed=flatbuffers/cbml_orders.fbs");
    println!("cargo:rerun-if-changed=json/cbml_order.schema.json");
    println!("cargo:rerun-if-changed=json/msdl_scenario.schema.json");
    println!("cargo:rerun-if-env-changed=POLEMOS_REGEN_FLATBUFFERS");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let gen_dir = manifest_dir.join("src").join("generated");

    let expected_files = [
        gen_dir.join("common_generated.rs"),
        gen_dir.join("state_delta_generated.rs"),
        gen_dir.join("cbml_orders_generated.rs"),
    ];

    if env::var("POLEMOS_REGEN_FLATBUFFERS").as_deref() == Ok("1") {
        let workspace_root = manifest_dir
            .parent()
            .and_then(|p| p.parent())
            .expect("workspace root");
        let local_flatc = workspace_root.join(".tools").join("bin").join("flatc.exe");
        let flatc_bin = if local_flatc.exists() {
            local_flatc
        } else {
            PathBuf::from("flatc")
        };

        let fbs_dir = manifest_dir.join("flatbuffers");
        let status = Command::new(flatc_bin)
            .arg("--rust")
            .arg("-I")
            .arg(&fbs_dir)
            .arg("-o")
            .arg(&gen_dir)
            .arg(fbs_dir.join("common.fbs"))
            .arg(fbs_dir.join("state_delta.fbs"))
            .arg(fbs_dir.join("cbml_orders.fbs"))
            .status()
            .expect("failed to execute flatc for POLEMOS_REGEN_FLATBUFFERS=1");

        assert!(status.success(), "flatc codegen failed");
    }

    for path in &expected_files {
        assert!(
            path.exists(),
            "missing committed FlatBuffers generated binding: {}",
            path.display()
        );
    }
}

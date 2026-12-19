use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let proto_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../proto");
    let file = "viewwire/v1/viewwire.proto";

    println!("cargo:rerun-if-changed={}", proto_root.join(file).display());

    let descriptors = protox::compile([file], [&proto_root])?;
    prost_build::Config::new().compile_fds(descriptors)?;
    Ok(())
}

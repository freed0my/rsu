//! Compiles the WGSL shader to SPIR-V with naga, so building needs nothing
//! beyond cargo (no glslc / Vulkan SDK on the build machine).

use naga::back::spv;
use naga::valid::{Capabilities, ValidationFlags, Validator};

fn compile_wgsl(src_path: &str, out_name: &str) {
    println!("cargo:rerun-if-changed={src_path}");
    let src = std::fs::read_to_string(src_path).unwrap_or_else(|e| panic!("read {src_path}: {e}"));
    let module =
        naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{src_path}:\n{}", e.emit_to_string(&src)));
    let info = Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{src_path} validation: {e:?}"));
    // No coordinate-space adjustment: the shader already works in Vulkan's
    // clip space (y down), which matches pixel coordinates.
    let options = spv::Options { flags: spv::WriterFlags::empty(), ..Default::default() };
    let words = spv::write_vec(&module, &info, &options, None).expect("SPIR-V generation");
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join(out_name);
    std::fs::write(out, bytes).unwrap_or_else(|e| panic!("write {out_name}: {e}"));
}

fn main() {
    compile_wgsl("src/shader.wgsl", "shader.spv");
    compile_wgsl("src/slider.wgsl", "slider.spv");
}

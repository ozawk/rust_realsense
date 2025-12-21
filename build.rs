use std::env;
use std::path::PathBuf;

fn main() {
    // 1. pkg-config でライブラリを探す
    // 実機(Ubuntu)なら通常はこれで /usr/lib/x86_64-linux-gnu などを発見できるはずです
    let library = pkg_config::probe_library("realsense2");

    match library {
        Ok(_) => {
            println!("cargo:info=realsense2 found via pkg-config");
        }
        Err(_) => {
            println!("cargo:warning=pkg-config failed to find realsense2, falling back to manual paths");
            
            // 2. 手動パス指定 (pkg-configが見つけられなかった場合の保険)
            println!("cargo:rustc-link-search=native=/usr/local/lib");
            println!("cargo:rustc-link-search=native=/usr/lib");
            println!("cargo:rustc-link-search=native=/usr/lib/x86_64-linux-gnu");
            println!("cargo:rustc-link-lib=dylib=realsense2");
        }
    }

    // 変更検知
    println!("cargo:rerun-if-changed=wrapper.h");

    // 3. Bindgenの設定
    let bindings = bindgen::Builder::default()
        .header("wrapper.h")
        .allowlist_function("rs2_.*")
        .allowlist_type("rs2_.*")
        .allowlist_var("rs2_.*")
        .allowlist_var("RS2_API_VERSION")
        .allowlist_var("RS2_API_MAJOR_VERSION")
        .allowlist_var("RS2_API_MINOR_VERSION")
        .allowlist_var("RS2_API_PATCH_VERSION")
        // Ubuntu標準のヘッダーパスを追加
        .clang_arg("-I/usr/include")
        .clang_arg("-I/usr/local/include")
        .generate()
        .expect("Unable to generate bindings");

    let out_path = PathBuf::from(env::var("OUT_DIR").unwrap());
    bindings
        .write_to_file(out_path.join("bindings.rs"))
        .expect("Couldn't write bindings!");
}

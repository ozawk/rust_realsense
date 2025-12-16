use std::env;
use std::path::PathBuf;

fn main() {
    let library = pkg_config::probe_library("realsense2");
    let mut include_paths = Vec::new();

    match library {
        Ok(lib) => {
            for path in lib.include_paths {
                include_paths.push(path);
            }
        }
        Err(_) => {
            // pkg-config が失敗した場合のフォールバック（手動パス指定）
            println!("cargo:warning=pkg-config failed, falling back to /usr/local");
            println!("cargo:rustc-link-search=native=/usr/local/lib");
            println!("cargo:rustc-link-lib=realsense2");
            include_paths.push(PathBuf::from("/usr/local/include"));
        }
    }

    // bindgen の設定：CヘッダーからRustバインディングを生成
    let mut builder = bindgen::Builder::default()
        .header("wrapper.h")
        .clang_arg("-fretain-comments-from-system-headers")
        .clang_arg("-fparse-all-comments");

    // Rustの標準型と競合する可能性のある定数をブロック
    builder = builder
        .blocklist_item("FP_NAN")
        .blocklist_item("FP_INFINITE")
        .blocklist_item("FP_ZERO")
        .blocklist_item("FP_SUBNORMAL")
        .blocklist_item("FP_NORMAL");

    // includeパスを追加
    for path in include_paths {
        builder = builder.clang_arg(format!("-I{}", path.to_string_lossy()));
    }

    // bindingsを生成
    let bindings = builder
        .generate()
        .expect("Unable to generate bindings");

    // 生成されたコードをbuildに出力
    let out_path = PathBuf::from(env::var("OUT_DIR").unwrap());
    bindings
        .write_to_file(out_path.join("bindings.rs"))
        .expect("Couldn't write bindings!");
}

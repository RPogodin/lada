use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=native/window.m");
    println!("cargo:rerun-if-changed=plugin/TrackHost.h");
    println!("cargo:rerun-if-changed=native/language.h");
    println!("cargo:rerun-if-changed=native/midi_output.h");
    println!("cargo:rerun-if-changed=native/midi_input.h");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        a => panic!("Unsupported macOS CPU {a}"),
    };
    let obj = out.join("window.o");
    assert!(
        Command::new("clang")
            .args([
                "-arch",
                arch,
                "-fobjc-arc",
                "-fblocks",
                "-O2",
                "-mmacosx-version-min=13.0",
                "-Wall",
                "-Wextra",
                "-Wno-unused-parameter",
                "-c",
                "native/window.m",
                "-o"
            ])
            .arg(&obj)
            .status()
            .expect("macOS Command Line Tools")
            .success()
    );
    assert!(
        Command::new("ar")
            .arg("rcs")
            .arg(out.join("liblada_native.a"))
            .arg(&obj)
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=lada_native");
    for name in [
        "Cocoa",
        "WebKit",
        "AudioToolbox",
        "UniformTypeIdentifiers",
        "CoreMIDI",
    ] {
        println!("cargo:rustc-link-lib=framework={name}");
    }
}

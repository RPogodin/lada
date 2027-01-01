use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=native/window.m");
    println!("cargo:rerun-if-changed=plugin/TrackHost.h");
    println!("cargo:rerun-if-changed=native/language.h");
    println!("cargo:rerun-if-changed=native/language.m");
    println!("cargo:rerun-if-changed=native/midi_output.h");
    println!("cargo:rerun-if-changed=native/midi_output.m");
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
    for module in ["language", "midi_output", "window"] {
        let obj = out.join(format!("{module}.o"));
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
                ])
                .arg(format!("native/{module}.m"))
                .arg("-o")
                .arg(&obj)
                .status()
                .expect("macOS Command Line Tools")
                .success()
        );
    }
    assert!(
        Command::new("ar")
            .arg("rcs")
            .arg(out.join("liblada_common.a"))
            .arg(out.join("language.o"))
            .arg(out.join("midi_output.o"))
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=lada_common");
    // Only the desktop binary needs the NSApplication delegate. Linking that
    // object into the library would also pull the complete GUI and bundled
    // manual into every stdio helper and every VST3.
    println!(
        "cargo:rustc-link-arg-bin=edo={}",
        out.join("window.o").display()
    );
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

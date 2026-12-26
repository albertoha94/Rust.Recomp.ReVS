//! Builds the native runner: compiles the generated C (build/recomp, derived
//! from the user's .ipa and never committed) with the shared runtime from
//! revs-check, in native mode (RC_NATIVE: no loop budget).
//!
//! Env override: REVS_RECOMP_DIR (default <repo>/build/recomp).
//!
//! With feature `dll` (release builds) the game's C is left out: it is loaded
//! at start from rc_game.dll (see src/game.rs), so the exe holds no game code.

use std::path::PathBuf;

fn main() {
    let pkg = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let runtime = pkg.join("../revs-check/runtime");
    let dll = std::env::var_os("CARGO_FEATURE_DLL").is_some();
    let recomp = std::env::var("REVS_RECOMP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| pkg.join("../../build/recomp"));
    println!("cargo:rerun-if-env-changed=REVS_RECOMP_DIR");
    // REVS_WATCH_BUILD=1 (research): memory watch compiled in (rc_cpu.h RC_WATCH, src/watch.rs).
    println!("cargo:rerun-if-env-changed=REVS_WATCH_BUILD");
    println!("cargo::rustc-check-cfg=cfg(rc_watch)");
    let watch = !dll && std::env::var_os("REVS_WATCH_BUILD").is_some();
    if watch {
        println!("cargo:rustc-cfg=rc_watch");
    }
    println!("cargo:rerun-if-changed={}", runtime.display());
    println!("cargo:rerun-if-changed={}", recomp.display());
    if !dll {
        game_c(&runtime, &recomp, watch);
    }

    // PVRTC decoder (vendor/PVRTDecompress, MIT).
    println!("cargo:rerun-if-changed=native/pvrtc.cpp");
    cc::Build::new().cpp(true).file(pkg.join("native/pvrtc.cpp")).opt_level(2).warnings(false).compile("revs_pvrtc");

    gl_bindings();
    // CARGO_CFG_TARGET_OS: the system being built for (build.rs itself runs on the build machine).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // SDL3 (static) reads audio device names from the registry.
        println!("cargo:rustc-link-lib=advapi32");
        // A symbol map next to the exe, to name the code a --watchdog sample was in.
        println!("cargo:rustc-link-arg-bins=/MAP");
        if !dll {
            exe_icon(&recomp);
        }
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        // SDL loads libusb-1.0.dylib by bare name (Xbox One / Series controllers
        // over USB, Switch 2 controllers); dyld tries such a name against the
        // caller's rpaths, so this finds the copy next to revs-run
        // (tools/build-libusb-mac.sh).
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,@executable_path");
    }
}

/// Developer builds (never the release, `dll`: it holds nothing of the
/// game): the .ipa's icon as the exe's (revs-analyze icon.rs), from the .ipa
/// build/image.json names (next to the generated C). Without one the exe keeps
/// the default icon.
fn exe_icon(recomp: &std::path::Path) {
    let Some(build) = recomp.parent() else { return };
    let image = build.join("image.json");
    println!("cargo:rerun-if-changed={}", image.display());
    let ipa = std::fs::read_to_string(&image)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| Some(PathBuf::from(v["path"].as_str()?)));
    let Some(ipa) = ipa else {
        println!("cargo:warning=no {}: the exe keeps the default icon", image.display());
        return;
    };
    println!("cargo:rerun-if-changed={}", ipa.display());
    match revs_analyze::icon::artwork(&ipa) {
        Ok(pic) => {
            let res = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("revs_icon.res");
            std::fs::write(&res, revs_analyze::icon::res_file(&pic)).unwrap();
            if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
                println!("cargo:rustc-link-arg-bins={}", res.display());
            }
        }
        Err(e) => println!("cargo:warning=the .ipa's icon: {e}; the exe keeps the default icon"),
    }
}

/// Compiles the generated C (developer builds) into the exe.
fn game_c(runtime: &std::path::Path, recomp: &std::path::Path, watch: bool) {
    let mut files: Vec<PathBuf> = std::fs::read_dir(recomp)
        .unwrap_or_else(|_| panic!("{} missing: run `revs-analyze recompile <ipa> build all` first", recomp.display()))
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "c"))
        .collect();
    files.sort();
    for f in &files {
        println!("cargo:rerun-if-changed={}", f.display());
    }
    let mut b = cc::Build::new();
    if watch {
        b.define("RC_WATCH", None);
    }
    b.file(runtime.join("rc_runtime.c"))
        .files(&files)
        .include(runtime)
        .define("RC_NATIVE", None)
        .opt_level(2)
        .warnings(false)
        // gcc / clang (Linux, macOS): never fuse a*b+c into one FMA. The game's
        // VFP multiplies and adds round separately; fusing would change results
        // on ARM hosts (Apple Silicon) and let a Local Match drift between a Mac
        // and a PC. (MSVC for x64 never fuses without /arch:AVX2.)
        .flag_if_supported("-ffp-contract=off")
        .compile("rc_game_native");
}

/// GL bindings for the GLES layer (the same set touchHLE generates).
fn gl_bindings() {
    use gl_generator::{Api, Fallbacks, GlobalGenerator, Profile, Registry};
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let mut f = std::fs::File::create(out.join("gl21compat.rs")).unwrap();
    Registry::new(
        Api::Gl,
        (2, 1),
        Profile::Compatibility,
        Fallbacks::None,
        [
            "GL_EXT_framebuffer_object",
            "GL_EXT_texture_filter_anisotropic",
            "GL_EXT_texture_lod_bias",
            "GL_ARB_matrix_palette",
            "GL_ARB_vertex_blend",
            "GL_EXT_blend_subtract",
        ],
    )
    .write_bindings(GlobalGenerator, &mut f)
    .unwrap();
    let mut f = std::fs::File::create(out.join("gles11.rs")).unwrap();
    Registry::new(
        Api::Gles1,
        (1, 1),
        Profile::Core,
        Fallbacks::None,
        [
            "GL_OES_framebuffer_object",
            "GL_OES_rgb8_rgba8",
            "GL_EXT_texture_filter_anisotropic",
            "GL_IMG_texture_compression_pvrtc",
            "GL_EXT_texture_lod_bias",
            "GL_EXT_texture_format_BGRA8888",
            "GL_OES_draw_texture",
            "GL_OES_mapbuffer",
            "GL_OES_compressed_paletted_texture",
            "GL_OES_matrix_palette",
            "GL_OES_blend_subtract",
        ],
    )
    .write_bindings(GlobalGenerator, &mut f)
    .unwrap();
}

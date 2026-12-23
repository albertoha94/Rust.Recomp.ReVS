//! Shared readers for the port tools: the .ipa and the game's Mach-O.
//!
//! RULE: these read the user's own .ipa at run time. Nothing derived from
//! the game is stored in this repository.

pub mod console;
pub mod icon;
pub mod image;
pub mod ipa;
pub mod macho;
pub mod eight;
pub mod patches;

/// Demangles an Itanium C++ name (Mach-O adds a leading underscore).
pub fn demangle(name: &str) -> Option<String> {
    let n = name.strip_prefix('_').unwrap_or(name);
    if !n.starts_with("_Z") {
        return None;
    }
    cpp_demangle::Symbol::new(n).ok().map(|s| s.to_string())
}

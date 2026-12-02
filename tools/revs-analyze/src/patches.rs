//! Changes to single instructions in the translated game code, made while
//! the C is written (`recompile`). Each one names an instruction by address
//! and says what changes on its C line (`L_<addr>: ...`):
//!
//! - `Const`: a constant becomes another (a field offset, a size, a bound).
//! - `Ea`: a number is added to the address the instruction reads or writes,
//!   however the compiler built that address in registers. The line then also
//!   calls `RC_PATCHED(ea)`, which does nothing except in research watch
//!   builds, where it checks that the access lands where it was moved to.
//! - `At`: the runner's `rc_at(c, at)` is called before the instruction runs
//!   (it sees and may change the registers).
//! - `Field`: an instruction that keeps 2 bits of a value (`n_ & 0x3`) gets
//!   the value through the runner's `rc_field(c, at, value, wide)` first.
//!   With `wide` its mask becomes 0x7 (a field read where the runner can give
//!   a value the 2 bits can't hold); without, it is only shown to the runner
//!   (the value before it is cut to 2 bits).
//! - `Players`: a constant that is the match's player count (less `less`)
//!   becomes the runner's `rc_players(c)` less `less`, read when it runs.
//!
//! Patching the C line, not the ARM instruction, means any new value works:
//! an ARM immediate can only hold some values, and a literal-pool word may be
//! shared by other instructions. Every patch must match exactly once, or the
//! recompile stops: a game build these weren't made for is never patched by
//! guesswork.
//!
//! RULE: only addresses and numbers live here, never game code.

use std::collections::BTreeMap;

/// One change on one instruction's line.
pub enum Patch {
    /// The constant `old` (as the C writes it, `0x11c0u`) becomes `new`.
    Const { at: u32, old: u32, new: u32 },
    /// `add` is added to the address the instruction reads or writes.
    Ea { at: u32, add: u32 },
    /// `rc_at(c, at)` before the instruction.
    At { at: u32 },
    /// A "& 0x3" whose value goes through `rc_field` (mask 0x7 with `wide`).
    Field { at: u32, wide: bool },
    /// The constant `old` becomes `rc_players(c) - less`.
    Players { at: u32, old: u32, less: u32 },
}

impl Patch {
    fn at(&self) -> u32 {
        match *self {
            Patch::Const { at, .. } | Patch::Ea { at, .. } | Patch::At { at } | Patch::Field { at, .. } | Patch::Players { at, .. } => at,
        }
    }

    /// The changed line, or why this line doesn't fit.
    fn apply(&self, line: &str) -> Result<String, String> {
        match *self {
            Patch::Const { old, new, .. } => {
                let (old, new) = (format!("0x{old:x}u"), format!("0x{new:x}u"));
                let n = line.matches(&old).count();
                if n != 1 {
                    return Err(format!("`{old}` found {n} times"));
                }
                Ok(line.replacen(&old, &new, 1))
            }
            Patch::Players { old, less, .. } => {
                let old = format!("0x{old:x}u");
                let n = line.matches(&old).count();
                if n != 1 {
                    return Err(format!("`{old}` found {n} times"));
                }
                Ok(line.replacen(&old, &format!("(rc_players(c) - {less}u)"), 1))
            }
            Patch::Ea { add, .. } => {
                // One address, not written back to a register (the register
                // would then point at the moved place for later accesses).
                if line.matches("ea = ").count() != 1 || line.contains("= ea;") {
                    return Err("not a single access".into());
                }
                let start = line.find("ea = ").unwrap() + "ea = ".len();
                let end = start + line[start..].find(';').ok_or("no end of address")?;
                Ok(format!("{}({}) + 0x{add:x}u; RC_PATCHED(ea){}", &line[..start], &line[start..end], &line[end..]))
            }
            Patch::At { at } => {
                let label = format!("L_{at:x}:");
                let rest = line.strip_prefix(&label).ok_or("no label")?;
                Ok(format!("{label} rc_at(c, 0x{at:x}u);{rest}"))
            }
            Patch::Field { at, wide } => {
                if line.matches("op2 = 0x3u;").count() != 1 || line.matches("res = n_ & op2;").count() != 1 {
                    return Err("not a single \"& 0x3\"".into());
                }
                let start = line.find("n_ = ").ok_or("no operand")? + "n_ = ".len();
                let end = start + line[start..].find(';').ok_or("no end of operand")?;
                let mut out = format!("{}rc_field(c, 0x{at:x}u, {}, {}u){}", &line[..start], &line[start..end], wide as u32, &line[end..]);
                if wide {
                    out = out.replacen("op2 = 0x3u;", "op2 = 0x7u;", 1);
                }
                Ok(out)
            }
        }
    }
}

/// All patches, by feature.
pub fn all() -> Vec<Patch> {
    crate::eight::patches()
}

/// Applies `all()` to the translated functions (start address -> C text).
/// Returns how many were made, or every patch that didn't fit.
pub fn apply(code: &mut BTreeMap<u32, String>) -> Result<usize, String> {
    let list = all();
    let mut bad = Vec::new();
    for p in &list {
        let at = p.at();
        let Some((_, text)) = code.range_mut(..=at).next_back() else {
            bad.push(format!("{at:#x}: no function"));
            continue;
        };
        let label = format!("L_{at:x}:");
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        let Some(i) = lines.iter().position(|l| l.starts_with(&label)) else {
            bad.push(format!("{at:#x}: no such instruction line"));
            continue;
        };
        match p.apply(&lines[i]) {
            Ok(new) => lines[i] = new,
            Err(why) => {
                bad.push(format!("{at:#x}: {why} in `{}`", lines[i].chars().take(120).collect::<String>()));
                continue;
            }
        }
        let mut joined = lines.join("\n");
        if text.ends_with('\n') {
            joined.push('\n');
        }
        *text = joined;
    }
    if bad.is_empty() {
        Ok(list.len())
    } else {
        Err(format!("{} of {} code patches don't fit this game build:\n  {}", bad.len(), list.len(), bad.join("\n  ")))
    }
}

#[cfg(test)]
mod tests {
    use super::Patch;

    #[test]
    fn const_and_ea() {
        let c = Patch::Const { at: 0, old: 0x11c0, new: 0x4568 };
        assert_eq!(
            c.apply("L_1: { op2 = 0x11c0u; n_ = c->r[4]; }").unwrap(),
            "L_1: { op2 = 0x4568u; n_ = c->r[4]; }"
        );
        assert!(c.apply("L_1: c->r[3] = 0x211c0u;").is_err());
        let e = Patch::Ea { at: 0, add: 0x33a8 };
        assert_eq!(
            e.apply("L_1: { ea = c->r[4] + c->r[3]; rc_wr32(c, ea, c->r[5]); }").unwrap(),
            "L_1: { ea = (c->r[4] + c->r[3]) + 0x33a8u; RC_PATCHED(ea); rc_wr32(c, ea, c->r[5]); }"
        );
        assert!(e.apply("L_1: { ea = c->r[3] + 4; c->r[3] = ea; }").is_err());
        let a = Patch::At { at: 0x1f };
        assert_eq!(a.apply("L_1f: { t = c->r[12]; rc_call(c, t); }").unwrap(), "L_1f: rc_at(c, 0x1fu); { t = c->r[12]; rc_call(c, t); }");
        let f = Patch::Field { at: 0x2a, wide: true };
        assert_eq!(
            f.apply("L_2a: { uint32_t op2 = 0x3u; uint32_t sc = c->c; uint32_t n_ = c->r[1]; uint32_t res = n_ & op2; c->r[1] = res; }").unwrap(),
            "L_2a: { uint32_t op2 = 0x7u; uint32_t sc = c->c; uint32_t n_ = rc_field(c, 0x2au, c->r[1], 1u); uint32_t res = n_ & op2; c->r[1] = res; }"
        );
        let n = Patch::Players { at: 0, old: 3, less: 1 };
        assert_eq!(n.apply("L_1: { op2 = 0x3u; n_ = c->r[2]; }").unwrap(), "L_1: { op2 = (rc_players(c) - 1u); n_ = c->r[2]; }");
        let peek = Patch::Field { at: 0x2a, wide: false };
        assert!(peek.apply("L_2a: { uint32_t op2 = 0x3u; uint32_t n_ = c->r[0]; uint32_t res = n_ & op2; c->r[0] = res; }").unwrap().contains("op2 = 0x3u; uint32_t n_ = rc_field(c, 0x2au, c->r[0], 0u);"));
    }
}

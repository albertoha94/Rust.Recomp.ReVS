//! Messages for a player who double-clicked a program: the window it opened
//! closes with it, before anything in it can be read.
//!
//! `hold_window` waits for Enter only when all of this is true, so a launcher,
//! a script or a pipe is never kept waiting:
//! - no `--option` was given (RecompLauncher always passes some; a double-click
//!   or a file dropped on the program never does);
//! - input, output and errors are all a real terminal (none is a pipe, a file
//!   or missing);
//! - the terminal window is this program's alone, so it closes with it:
//!   Windows: no other process uses the console, and it has a window that
//!   wasn't asked to be hidden. Linux: the program leads its terminal's session
//!   (a file manager's "Run in terminal"; from a shell, the shell does) and it
//!   isn't an SSH login. macOS: never, Terminal keeps the window open itself.

use std::io::Write;

/// Waits for Enter if the window would close with the program before its
/// messages can be read (see above). `args`: the program's, without its name.
pub fn hold_window(args: &[String]) {
    if !may_wait(args, own_window()) {
        return;
    }
    print!("\nPress Enter to close this window.");
    let _ = std::io::stdout().flush();
    let _ = std::io::stdin().read_line(&mut String::new());
}

fn may_wait(args: &[String], own_window: bool) -> bool {
    own_window && !args.iter().any(|a| a.trim_start().starts_with('-'))
}

#[cfg(windows)]
fn own_window() -> bool {
    use std::ffi::c_void;
    #[repr(C)]
    struct StartupInfo {
        cb: u32,
        names: [*mut c_void; 3],
        place: [u32; 7],
        flags: u32,
        show_window: u16,
        reserved: u16,
        rest: [*mut c_void; 4],
    }
    extern "system" {
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn GetConsoleWindow() -> *mut c_void;
        fn GetStartupInfoW(info: *mut StartupInfo);
        fn FlushConsoleInputBuffer(handle: *mut c_void) -> i32;
    }
    const STARTF_USESHOWWINDOW: u32 = 1;
    unsafe {
        // Input, output, errors. GetConsoleMode fails for anything but a console.
        let input = GetStdHandle(-10i32 as u32);
        let consoles = [-10i32, -11, -12].iter().all(|&h| GetConsoleMode(GetStdHandle(h as u32), &mut 0) != 0);
        let mut list = [0u32; 2];
        let alone = consoles && GetConsoleProcessList(list.as_mut_ptr(), 2) == 1;
        let mut info: StartupInfo = std::mem::zeroed();
        GetStartupInfoW(&mut info);
        let hidden = info.flags & STARTF_USESHOWWINDOW != 0 && info.show_window == 0;
        let own = alone && !hidden && !GetConsoleWindow().is_null();
        if own {
            // An Enter pressed while the setup worked doesn't close it.
            FlushConsoleInputBuffer(input);
        }
        own
    }
}

#[cfg(target_os = "linux")]
fn own_window() -> bool {
    use std::io::IsTerminal;
    extern "C" {
        fn getsid(pid: i32) -> i32;
    }
    std::io::stdin().is_terminal()
        && std::io::stdout().is_terminal()
        && std::io::stderr().is_terminal()
        && unsafe { getsid(0) } == std::process::id() as i32
        && std::env::var_os("SSH_CONNECTION").is_none()
}

#[cfg(not(any(windows, target_os = "linux")))]
fn own_window() -> bool {
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn options_never_wait() {
        let args = |v: &[&str]| v.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        assert!(super::may_wait(&[], true));
        assert!(super::may_wait(&args(&["D:\\my games\\game.ipa"]), true));
        assert!(!super::may_wait(&args(&["--ipa=a.ipa", "--out=game"]), true));
        assert!(!super::may_wait(&args(&["game", "--home=saves"]), true));
        assert!(!super::may_wait(&[], false));
    }
}

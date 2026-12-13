#![no_main]

use std::ffi::OsString;

use libfuzzer_sys::fuzz_target;

#[path = "../../cli/src/args.rs"]
mod args;

#[cfg(unix)]
fn argument(bytes: &[u8]) -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(bytes.to_vec())
}

#[cfg(not(unix))]
fn argument(bytes: &[u8]) -> OsString {
    String::from_utf8_lossy(bytes).into_owned().into()
}

fuzz_target!(|bytes: &[u8]| {
    let tokens = bytes.split(|&byte| byte == b'\0').map(argument);
    let _ = args::parse(tokens);
});

//! The bans each tool lifts, which say what of the host it reaches. A tool
//! holds every ban that is not in its list.

/// What the quality baseline reaches: it starts the tools, reads its
/// arguments, its environment and the manifest of pins, and writes the
/// step's summary and a SARIF log.
pub(super) const CHECK: &[&str] = &[
    "std::env::args_os",
    "std::env::vars_os",
    "std::fs::read_to_string",
    "std::fs::write",
    "std::fs::create_dir_all",
    "std::fs::remove_dir_all",
    "std::fs::remove_file",
    "std::fs::OpenOptions",
    "std::process::Command",
];

/// What the command that shoots pages reaches: it starts the browser on a
/// profile it makes and removes, waits for it to say where it listens,
/// reads its arguments and the PATH, and writes each PNG and the manifest.
pub(super) const SHOTS: &[&str] = &[
    "std::env::args_os",
    "std::env::vars_os",
    "std::env::temp_dir",
    "std::fs::read_to_string",
    "std::fs::write",
    "std::fs::create_dir_all",
    "std::fs::remove_dir_all",
    "std::thread::sleep",
    "std::fs::File",
    "std::process::Command",
];

/// What the command that builds a crate for the browser reaches: it starts
/// cargo and the pinned tools, reads its arguments, its environment, the
/// page and what the tools wrote, keeps a tool it downloaded, and writes
/// the files in place of those a build before wrote.
pub(super) const BUNDLE: &[&str] = &[
    "std::env::args_os",
    "std::env::vars_os",
    "std::fs::read",
    "std::fs::read_dir",
    "std::fs::write",
    "std::fs::create_dir_all",
    "std::fs::remove_dir_all",
    "std::fs::remove_file",
    "std::fs::rename",
    "std::process::Command",
];

/// What the command a script asks by reaches: it reads its arguments. Its
/// environment is read through `EnvSecrets` and its network through `Http`.
pub(super) const ASK: &[&str] = &["std::env::args_os"];

//! Every port has a fake.
//!
//! The sources of every crate are read when the test runs, so a port in a new
//! file or a new crate is noticed as well: the crate is placed in the table of
//! `lunarlight-arch`, and its directory is read with the others.

#[cfg(test)]
mod ports {
    use std::fs;
    use std::path::{Path, PathBuf};

    /// The directory that holds every crate.
    const CRATES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

    /// What lies beside or above this crate, whose ports it does not fake.
    const BESIDE: [&str; 4] = [
        "lunarlight-arch",
        "lunarlight-cassette",
        "lunarlight-doctor",
        "lunarlight-testkit",
    ];

    /// What every crate of Moth is named by: the framework stands above the
    /// kit's five layers, and no crate of the kit names a crate of it.
    const FRAMEWORK: &str = "lunarlight-moth";

    /// Every Rust source under `directory`, but for the unit tests, whose
    /// ports are made up for the test.
    fn sources(directory: &Path) -> String {
        let mut entries: Vec<PathBuf> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.file_stem().is_none_or(|stem| stem != "tests"))
            .collect();
        entries.sort();
        entries
            .iter()
            .map(|path| {
                if path.is_dir() {
                    sources(path)
                } else if path.extension().is_some_and(|kind| kind == "rs") {
                    String::from_utf8(fs::read(path).unwrap()).unwrap()
                } else {
                    String::new()
                }
            })
            .collect()
    }

    /// The ports `source` declares, services (`: Sync`) and connections
    /// (`: Send`) alike, without the twin each has as a trait object.
    ///
    /// A trait over a type of its caller's, `Handler<M>`, is no port: any
    /// closure of the caller's is one, and there is nothing outside the
    /// program to stand in for.
    fn ports(source: &str) -> Vec<&str> {
        source
            .lines()
            .filter_map(|line| {
                let declared = line.trim_start().strip_prefix("pub trait ")?;
                declared
                    .split_once(": Sync")
                    .or_else(|| declared.split_once(": Send"))
            })
            .map(|(name, _)| name)
            .filter(|name| !name.starts_with("Dyn") && !name.contains('<'))
            .collect()
    }

    /// What the name of a fake begins with: it does what the port says in
    /// memory, answers a script, or stands still until a test moves it.
    const FAKES: [&str; 3] = ["Fake", "Scripted", "Stopped"];

    fn faked(port: &str, fakes: &str) -> bool {
        let named = |kind: &str| {
            let implemented = format!("\nimpl {port} for {kind}");
            fakes
                .split(&implemented)
                .skip(1)
                .any(|rest| rest.starts_with(|next: char| next.is_ascii_uppercase()))
        };
        FAKES.into_iter().any(named)
    }

    #[test]
    fn every_port_has_a_fake() {
        let crates = Path::new(CRATES);
        let fakes = sources(&crates.join("lunarlight-testkit/src"));
        let mut found = 0_usize;
        let mut missing = Vec::new();
        let mut components: Vec<PathBuf> = fs::read_dir(crates)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.join("src").is_dir())
            .collect();
        components.sort();
        for component in components {
            let name = component
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if BESIDE.contains(&name.as_str()) || name.starts_with(FRAMEWORK) {
                continue;
            }
            let source = sources(&component.join("src"));
            for port in ports(&source) {
                found = found.saturating_add(1);
                if !faked(port, &fakes) {
                    missing.push(format!("{port} of {name}"));
                }
            }
        }
        assert_eq!(
            missing,
            Vec::<String>::new(),
            "these ports have no fake in lunarlight-testkit"
        );
        assert!(found > 0, "no port was found, so none was looked at");
    }

    #[test]
    fn a_port_is_a_public_trait_that_asks_for_sync_or_send() {
        let source = "pub trait Clock: Sync {\npub trait DynClock: Sync {\npub trait Explain {\n\
                      trait Own: Sync {\npub trait Timer: Sync + Debug {\n\
                      port! {\n    pub trait Secrets: Sync {\n    pub trait DynSecrets;\n\
                      pub trait Handler<M>: Sync {\n\
                      pub trait Stream: Send {\npub trait DynStream: Send {";
        assert_eq!(ports(source), ["Clock", "Timer", "Secrets", "Stream"]);
        assert!(faked("Clock", "\nimpl Clock for StoppedClock {"));
        assert!(!faked("Clock", "\nimpl Clock for Stopped {"));
        assert!(!faked("Clock", "\nimpl Clock for Ticking {"));
    }
}

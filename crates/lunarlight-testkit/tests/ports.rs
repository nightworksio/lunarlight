//! Every port has a fake.
//!
//! The sources of every crate are built into the test, because a component reads
//! no file. A port in a new file or a new crate is noticed as well: the file is
//! declared in one that was there, and the crate is placed in the table of
//! `lunarlight-arch`.

#[cfg(test)]
mod ports {
    use include_dir::{Dir, DirEntry, include_dir};

    static CRATES: Dir = include_dir!("$CARGO_MANIFEST_DIR/..");

    /// What lies beside or above this crate, whose ports it does not fake.
    const BESIDE: [&str; 4] = [
        "lunarlight-arch",
        "lunarlight-cassette",
        "lunarlight-doctor",
        "lunarlight-testkit",
    ];

    /// Every Rust source under `directory`.
    fn sources(directory: &'static Dir) -> String {
        let text = |entry: &'static DirEntry| match entry {
            DirEntry::Dir(directory) => sources(directory),
            DirEntry::File(file) if file.path().extension().is_some_and(|kind| kind == "rs") => {
                file.contents_utf8().unwrap_or_default().to_owned()
            }
            DirEntry::File(_) => String::new(),
        };
        directory.entries().iter().map(text).collect()
    }

    /// The ports `source` declares, without the twin each has as a trait object.
    fn ports(source: &str) -> Vec<&str> {
        source
            .lines()
            .filter_map(|line| line.strip_prefix("pub trait ")?.split_once(": Sync"))
            .map(|(name, _)| name)
            .filter(|name| !name.starts_with("Dyn"))
            .collect()
    }

    fn faked(port: &str, fakes: &str) -> bool {
        ["Fake", "Scripted"]
            .iter()
            .any(|kind| fakes.contains(&format!("\nimpl {port} for {kind}")))
    }

    #[test]
    fn every_port_has_a_fake() {
        let fakes = sources(CRATES.get_dir("lunarlight-testkit/src").unwrap());
        let mut found = 0;
        for component in CRATES.dirs() {
            let name = component.path().display().to_string();
            if BESIDE.contains(&name.as_str()) {
                continue;
            }
            let source = sources(component);
            for port in ports(&source) {
                found += 1;
                assert!(
                    faked(port, &fakes),
                    "the port {port} of {name} has no fake in lunarlight-testkit"
                );
            }
        }
        assert!(found > 0, "no port was found, so none was looked at");
    }

    #[test]
    fn a_port_is_a_public_trait_that_asks_for_sync() {
        let source = "pub trait Clock: Sync {\npub trait DynClock: Sync {\npub trait Explain {\n\
                      trait Own: Sync {\npub trait Timer: Sync + Debug {";
        assert_eq!(ports(source), ["Clock", "Timer"]);
        assert!(faked("Clock", "\nimpl Clock for FakeClock {"));
        assert!(!faked("Clock", "\nimpl Clock for Stopped {"));
    }
}

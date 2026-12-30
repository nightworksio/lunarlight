//! The rows of what proves the others.

use crate::table::{CASSETTE, Component, Layer, TESTKIT, ambient, core};

/// Every crate of the proof layer.
pub(super) const PROOF: &[Component] = &[
    // The golden files: a fixture directory is listed and read, an opt-in
    // variable asks for the goldens to be written again, and the tests make
    // their own directories to read. A test's scratch directory is made
    // under the system's temporary directory where nothing stood, and
    // removed when the test ends. A port on loopback is bound and held,
    // never accepted from, for the test of a client's time to connect,
    // behind its `silent` feature. A program is started for the test that
    // runs one, behind its `program` feature, so that a crate which starts
    // none lifts no ban for its tests. Its fake bucket and its scripted
    // databases are the host's a test of the Spin backends runs over, so it
    // names that adapter, behind its `store-spin` feature, and its fake
    // function and fake server are what Lambda's runtime is handed, so it
    // names that adapter, behind its `aws-lambda` feature: a fake of what
    // an adapter is built on is written against the adapter's own trait.
    // Its fake check is `doctor`'s port, a rank below it.
    Component {
        rank: 1,
        adapters: &["lunarlight-aws-lambda", "lunarlight-store-spin"],
        ..ambient(
            TESTKIT,
            Layer::Proof,
            &[
                "std::env::var_os",
                "std::env::temp_dir",
                "std::fs::read",
                "std::fs::read_dir",
                "std::fs::write",
                "std::fs::create_dir",
                "std::fs::create_dir_all",
                "std::fs::remove_dir_all",
                "std::fs::File",
                "std::net::TcpListener",
                "std::process::Command",
            ],
        )
    },
    core(CASSETTE, Layer::Proof),
    core("lunarlight-doctor", Layer::Proof),
];

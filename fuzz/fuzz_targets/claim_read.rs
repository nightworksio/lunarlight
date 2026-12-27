//! Any bytes read as a claim's file never stop the process. What is read is
//! written back as the same bytes, within the bound, and names a holder and
//! a presence of one line each; a refusal names its kind.
//!
//! Any claims watched, look after look, are silent only once the sleeps
//! since the first look that saw them so add up to their own lifetime.

#![no_main]

use std::collections::BTreeMap;
use std::time::Duration;

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_claim::{Fence, MOST_RECORD_BYTES, Record, Watch};

/// One claim that stands, at a number of a few, so that looks meet.
#[derive(Debug, Arbitrary)]
struct Standing {
    fence: u8,
    beat: u8,
    lifetime_ms: u16,
}

#[derive(Debug, Arbitrary)]
struct Input {
    raw: Vec<u8>,
    /// How long each look came after the one before, and what it saw.
    looks: Vec<(u16, Vec<Standing>)>,
}

/// Reads `bytes`, and holds what is read to its promises.
fn held(bytes: &[u8]) {
    match Record::read(bytes) {
        Ok(record) => {
            assert!(bytes.len() <= MOST_RECORD_BYTES);
            assert_eq!(record.to_string().as_bytes(), bytes);
            assert!(!record.lifetime().is_zero());
            assert!(!record.holder().is_empty() && !record.holder().contains('\n'));
            assert!(
                record
                    .presence()
                    .is_none_or(|name| !name.is_empty() && name != "-")
            );
        }
        Err(error) => assert_ne!(error.kind(), ""),
    }
}

fuzz_target!(|input: Input| {
    held(&input.raw);
    let mut watch = Watch::new();
    // What stands at each number, and how long it was seen unchanged.
    let mut seen: BTreeMap<Fence, (Record, Duration)> = BTreeMap::new();
    for (slept, claims) in &input.looks {
        let slept = Duration::from_millis(u64::from(*slept));
        let mut standing = BTreeMap::new();
        for claim in claims {
            let written = format!(
                "lunarlight-claim 1\nstate held\nbeat {}\nlifetime-ms {}\npresence -\nholder x\n",
                claim.beat,
                u32::from(claim.lifetime_ms) + 1,
            );
            held(written.as_bytes());
            let fence = Fence::read(&(claim.fence % 4 + 1).to_string()).unwrap();
            standing.insert(fence, Record::read(written.as_bytes()).unwrap());
        }
        watch.look(&standing, slept);
        seen = standing
            .into_iter()
            .map(|(fence, record)| {
                let silent = match seen.get(&fence) {
                    Some((before, silent)) if *before == record => *silent + slept,
                    _ => Duration::ZERO,
                };
                (fence, (record, silent))
            })
            .collect();
        for (fence, (record, silent)) in &seen {
            assert_eq!(watch.is_silent(*fence), *silent >= record.lifetime());
        }
    }
});

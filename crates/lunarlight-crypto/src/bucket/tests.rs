use super::*;

fn count(count: u32) -> NonZeroU32 {
    NonZeroU32::new(count).unwrap()
}

#[test]
fn a_bucket_is_the_first_word_below_the_limit_by_its_remainder() {
    // Worked out by Python's hashlib and the module's rule, outside the crate.
    assert_eq!(bucket("checkout", "user-1", count(1)), 0);
    assert_eq!(bucket("checkout", "user-1", count(2)), 1);
    assert_eq!(bucket("checkout", "user-1", count(3)), 0);
    assert_eq!(bucket("checkout", "user-1", count(7)), 4);
    assert_eq!(bucket("checkout", "user-1", count(100)), 31);
    assert_eq!(bucket("checkout", "user-1", count(u32::MAX)), 871_198_731);
}

#[test]
fn a_digest_whose_eight_words_are_past_the_limit_is_hashed_again() {
    let half = count((1 << 31) + 1);
    // The digest of `subject-26` passes over its eight words, and that of
    // `subject-9765` over sixteen.
    assert_eq!(bucket("checkout", "subject-26", half), 830_934_361);
    assert_eq!(bucket("checkout", "subject-9765", half), 1_045_482_566);
    // Every word at or past the limit is passed over, and the first below it
    // taken: a digest of eight words just past it, then one just below.
    let past = Digest::from_bytes([0xff; 32]);
    let again: [u8; 32] = Sha256::digest([0xff; 32]).into();
    assert_eq!(past.bucket(half), Digest::from_bytes(again).bucket(half));
    let mut words = [0x80, 0, 0, 1].repeat(8);
    words[28..].copy_from_slice(&[0x80, 0, 0, 0]);
    let below = Digest::from_bytes(words.try_into().unwrap());
    assert_eq!(below.bucket(half), 1 << 31);
}

#[test]
fn every_bucket_is_as_likely_as_every_other() {
    let mut seen = [0_u32; 3];
    for subject in 0..3000 {
        let bucket = bucket("spread", &subject.to_string(), count(3));
        seen[usize::try_from(bucket).unwrap()] += 1;
    }
    assert!(
        seen.iter().all(|&had| (900..1100).contains(&had)),
        "{seen:?}"
    );
}

#[test]
fn a_rollout_only_adds_subjects_as_its_share_rises() {
    // `user-1`'s place in `new-search` is 26.
    assert!(!rollout("new-search", "user-1", 0));
    assert!(!rollout("new-search", "user-1", 26));
    assert!(rollout("new-search", "user-1", 27));
    assert!(rollout("new-search", "user-1", 100));
    assert!(rollout("new-search", "user-1", u8::MAX));
    let reached = |percent| {
        (0..1000)
            .filter(|subject| rollout("new-search", &format!("user-{subject}"), percent))
            .count()
    };
    assert_eq!(reached(0), 0);
    assert_eq!(reached(100), 1000);
    let fifth = reached(20);
    assert!((150..250).contains(&fifth), "{fifth}");
    assert!(reached(21) >= fifth);
}

#[test]
fn a_rollout_and_an_experiment_of_one_name_are_apart() {
    let in_both = (0..1000)
        .filter(|subject| {
            let subject = format!("user-{subject}");
            bucket("same", &subject, count(2)) == 0 && rollout("same", &subject, 50)
        })
        .count();
    assert!((200..300).contains(&in_both), "{in_both}");
}

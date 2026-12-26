//! The laws of a merge, held over inputs drawn from a seed: the same
//! thousands of small maps and texts on every run, so a failure is found
//! again by running the test again.

#[cfg(test)]
mod laws {
    use std::collections::BTreeMap;

    use lunarlight_merge::{
        Conflict, Equal, Hunk, Limits, Merged, TextMerge, TextOptions, merge, merge_text,
    };

    /// Numbers drawn from a seed, by Marsaglia's xorshift: the same ones
    /// for the same seed, and spread well enough to reach every small
    /// input.
    struct Drawn(u64);

    impl Drawn {
        /// A number below `below`.
        fn below(&mut self, below: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            usize::try_from(self.0 % u64::try_from(below).unwrap()).unwrap()
        }

        /// A map of up to four of five keys, each with one of three values.
        fn map(&mut self) -> BTreeMap<&'static str, usize> {
            let keys = ["a", "b", "c", "d", "e"];
            (0..self.below(5))
                .map(|_| (keys[self.below(keys.len())], self.below(3)))
                .collect()
        }

        /// A text of up to seven of a few lines, some of which end in
        /// `\r\n`, whose last line may have no line end.
        fn text(&mut self) -> String {
            let lines = ["a\n", "b\n", "c\n", "a\r\n", "\n"];
            let mut text: String = (0..self.below(8))
                .map(|_| lines[self.below(lines.len())])
                .collect();
            text.push_str(["", "", "z", "a"][self.below(4)]);
            text
        }
    }

    /// `merged` with ours and theirs in each other's place.
    fn swapped<K, B, V>(merged: Merged<K, B, V>) -> Merged<K, B, V> {
        let conflicts = merged.conflicts.into_iter().map(|conflict| Conflict {
            ours: conflict.theirs,
            theirs: conflict.ours,
            kind: conflict.kind.swapped(),
            ..conflict
        });
        Merged {
            merged: merged.merged,
            conflicts: conflicts.collect(),
        }
    }

    #[test]
    fn maps_merge_by_the_laws() {
        let mut drawn = Drawn(0x9E37_79B9_7F4A_7C15);
        for _ in 0..20_000 {
            let (base, ours, theirs) = (drawn.map(), drawn.map(), drawn.map());
            // A map merged with itself over itself is that map.
            let itself = merge(&ours, &ours, &ours, &Equal);
            assert_eq!((itself.merged, itself.conflicts), (ours.clone(), vec![]));
            // A change on one side alone survives.
            let one_sided = merge(&base, &ours, &base, &Equal);
            assert_eq!(
                (one_sided.merged, one_sided.conflicts),
                (ours.clone(), vec![])
            );
            let other_sided = merge(&base, &base, &theirs, &Equal);
            assert_eq!(
                (other_sided.merged, other_sided.conflicts),
                (theirs.clone(), vec![])
            );
            // The sides in each other's place settle the same, and name the
            // same conflicts from the other side.
            let merged = merge(&base, &ours, &theirs, &Equal);
            assert_eq!(swapped(merge(&base, &theirs, &ours, &Equal)), merged);
            // A key is settled or in conflict, never both, and a key in
            // conflict is one the sides hold differently.
            for conflict in &merged.conflicts {
                assert!(!merged.merged.contains_key(conflict.key));
                assert_ne!(conflict.ours, conflict.theirs);
                assert_eq!(conflict.base, base.get(conflict.key).copied());
                assert_eq!(conflict.ours, ours.get(conflict.key).copied());
                assert_eq!(conflict.theirs, theirs.get(conflict.key).copied());
            }
            // A settled key is as one of the sides holds it.
            for (key, value) in &merged.merged {
                assert!(ours.get(key) == Some(value) || theirs.get(key) == Some(value));
            }
        }
    }

    /// `merged` with ours and theirs in each other's place.
    fn swapped_text(merged: TextMerge) -> TextMerge {
        let hunks = merged.hunks.into_iter().map(|hunk| match hunk {
            Hunk::Conflict { base, ours, theirs } => Hunk::Conflict {
                base,
                ours: theirs,
                theirs: ours,
            },
            clean @ Hunk::Clean(_) => clean,
        });
        TextMerge {
            hunks: hunks.collect(),
            clean: merged.clean,
        }
    }

    #[test]
    fn texts_merge_by_the_laws() {
        let options = TextOptions::new();
        let merged = |base: &str, ours: &str, theirs: &str| {
            merge_text(base, ours, theirs, &options).unwrap()
        };
        let mut drawn = Drawn(0xD1B5_4A32_D192_ED03);
        for _ in 0..20_000 {
            let (base, ours, theirs) = (drawn.text(), drawn.text(), drawn.text());
            // A text merged with itself over itself is that text.
            assert_eq!(merged(&ours, &ours, &ours).text(), Some(ours.clone()));
            // A change on one side alone survives, whichever side it is.
            assert_eq!(merged(&base, &ours, &base).text(), Some(ours.clone()));
            assert_eq!(merged(&base, &base, &theirs).text(), Some(theirs.clone()));
            // Two sides that came to the same text merge to it.
            assert_eq!(merged(&base, &ours, &ours).text(), Some(ours.clone()));
            // The sides in each other's place merge to the same parts.
            let woven = merged(&base, &ours, &theirs);
            assert_eq!(swapped_text(merged(&base, &theirs, &ours)), woven);
            assert_eq!(woven.clean, woven.hunks.iter().all(Hunk::is_clean));
            assert_eq!(woven.text().is_some(), woven.clean);
            // Texts are merged within the lines the longest of them has,
            // and within no fewer.
            let lines = |text: &str| text.split_inclusive('\n').count();
            let most = lines(&base).max(lines(&ours)).max(lines(&theirs));
            let within =
                |limits| merge_text(&base, &ours, &theirs, &TextOptions::new().limits(limits)).ok();
            assert_eq!(within(Limits::new().lines(most)), Some(woven.clone()));
            if let Some(fewer) = most.checked_sub(1) {
                assert_eq!(within(Limits::new().lines(fewer)), None);
            }
            // No side differs from the base by more lines than the two
            // have together.
            let both = lines(&base) + lines(&ours).max(lines(&theirs));
            assert_eq!(within(Limits::new().edits(both)), Some(woven));
        }
    }
}

use super::*;

#[test]
fn the_pads_of_an_aligned_group_stop_once_they_pass_the_bytes() {
    let text = "<?php return [\n    'a'  => 'x',\n    'bb' => 'y',\n    'c'  => 'z',\n];";
    let root = super::super::read::read(text).unwrap();
    let pads = |most| {
        Edit::new(text, &root, most)
            .realigned(&root, 0..3, 12, None)
            .into_iter()
            .map(|(range, with)| (range, with.len()))
            .collect::<Vec<_>>()
    };
    let all = pads(usize::MAX);
    assert_eq!(all.len(), 3);
    let first = all[0].1;
    // A pad is written while those before it are no longer than the
    // bytes, as long as them included.
    assert_eq!(pads(first - 1), all[..1]);
    assert_eq!(pads(first), all[..2]);
}

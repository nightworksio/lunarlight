//! Every short text of a few pieces, which the tests hold each glob and
//! each path of to what they should do.

/// Every text of up to `longest` of `pieces`, each joined as it is.
pub(crate) fn every(pieces: &[&str], longest: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut last = all.clone();
    for _ in 0..longest {
        last = last
            .iter()
            .flat_map(|text| pieces.iter().map(move |piece| format!("{text}{piece}")))
            .collect();
        all.extend(last.iter().cloned());
    }
    all
}

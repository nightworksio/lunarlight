use std::time::Duration;

use super::*;

#[test]
fn limits_are_those_of_an_otlp_batch_exporter_unless_set() {
    let limits = Limits::default();
    assert_eq!(limits, Limits::new());
    assert_eq!(
        (
            limits.most_records(),
            limits.most_batch(),
            limits.most_attributes(),
            limits.most_value(),
            limits.most_wait(),
            limits.most_series(),
            limits.most_bytes()
        ),
        (
            2048,
            512,
            128,
            4096,
            Duration::from_secs(5),
            2000,
            8_388_608
        )
    );
    let set = Limits::new()
        .records(1)
        .batch(0)
        .attributes(2)
        .value(3)
        .wait(Duration::from_millis(4))
        .series(0)
        .bytes(5);
    assert_eq!(
        (
            set.most_records(),
            set.most_batch(),
            set.most_attributes(),
            set.most_value(),
            set.most_wait(),
            set.most_series(),
            set.most_bytes()
        ),
        (1, 1, 2, 3, Duration::from_millis(4), 1, 5)
    );
    assert_eq!(Limits::new().batch(7).most_batch(), 7);
    assert_eq!(Limits::new().series(7).most_series(), 7);
}

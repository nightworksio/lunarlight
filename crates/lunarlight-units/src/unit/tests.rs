use super::{System, Unit};

#[test]
fn each_unit_is_its_step_times_the_one_before() {
    for system in System::ALL {
        let units = system.units();
        assert_eq!(units[0], Unit::Byte);
        for pair in units.windows(2) {
            assert_eq!(pair[0].bytes() * system.step(), pair[1].bytes(), "{pair:?}");
        }
    }
}

#[test]
fn every_unit_is_in_one_system_or_is_the_byte() {
    for unit in Unit::ALL {
        let held = System::ALL
            .into_iter()
            .filter(|system| system.units().contains(&unit))
            .count();
        assert_eq!(held, if unit == Unit::Byte { 2 } else { 1 }, "{unit:?}");
    }
}

#[test]
fn each_unit_is_written_and_found_as_its_symbol_alone() {
    let names: Vec<&str> = Unit::ALL.into_iter().map(Unit::name).collect();
    assert_eq!(
        names,
        [
            "B", "kB", "MB", "GB", "TB", "PB", "EB", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"
        ]
    );
    for unit in Unit::ALL {
        assert_eq!(Unit::named(unit.name()), Some(unit));
    }
    for other in ["", "b", "KB", "kb", "kib", "K", "ZB", "bytes"] {
        assert_eq!(Unit::named(other), None, "{other:?}");
    }
}

#[test]
fn a_system_is_named_and_counts_in_its_step() {
    assert_eq!(
        System::ALL.map(|system| (system.name(), system.step())),
        [("decimal", 1000), ("binary", 1024)]
    );
    assert_eq!(Unit::Exabyte.bytes(), 10_u64.pow(18));
    assert_eq!(Unit::Exbibyte.bytes(), 2_u64.pow(60));
}

#[test]
fn a_system_is_read_back_by_its_name() {
    for system in System::ALL {
        assert_eq!(System::named(system.name()), Some(system));
    }
    assert_eq!(System::named("Decimal"), None);
    assert_eq!(System::nearest("decmal"), Some(System::Decimal));
}

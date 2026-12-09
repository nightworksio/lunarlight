use super::*;

fn of(address: &str) -> Option<Carried> {
    Carried::of(address.parse().unwrap())
}

fn v4(address: &str) -> Ipv4Addr {
    address.parse().unwrap()
}

#[test]
fn each_form_is_named_with_the_ipv4_address_it_carries() {
    for (address, name, ipv4) in [
        ("::ffff:192.0.2.1", "mapped", "192.0.2.1"),
        ("::ffff:0.0.0.0", "mapped", "0.0.0.0"),
        ("::192.0.2.1", "compatible", "192.0.2.1"),
        ("::2", "compatible", "0.0.0.2"),
        ("::1:0", "compatible", "0.1.0.0"),
        ("::ffff:0:192.0.2.1", "translated", "192.0.2.1"),
        ("64:ff9b::192.0.2.1", "nat64", "192.0.2.1"),
        ("2002:c000:201::1", "6to4", "192.0.2.1"),
        (
            "2002:c000:201:ffff:ffff:ffff:ffff:ffff",
            "6to4",
            "192.0.2.1",
        ),
        (
            "2001:0:4136:e378:8000:63bf:3fff:fdd2",
            "teredo",
            "192.0.2.45",
        ),
        ("fe80::5efe:192.0.2.1", "isatap", "192.0.2.1"),
        ("2001:db8::200:5efe:192.0.2.1", "isatap", "192.0.2.1"),
    ] {
        let carried = of(address).unwrap();
        assert_eq!(carried.name(), name, "{address}");
        assert_eq!(carried.ipv4(), v4(ipv4), "{address}");
    }
}

#[test]
fn teredo_carries_its_server_and_its_client_inverted() {
    let carried = of("2001:0:4136:e378:8000:63bf:3fff:fdd2").unwrap();
    assert_eq!(
        carried,
        Carried::Teredo {
            server: v4("65.54.227.120"),
            client: v4("192.0.2.45"),
        }
    );
    assert_eq!(carried.server(), Some(v4("65.54.227.120")));
    assert_eq!(of("::ffff:192.0.2.1").unwrap().server(), None);
}

#[test]
fn the_forms_of_a_prefix_come_before_isatap() {
    assert_eq!(
        of("2002:c000:201::5efe:203.0.113.1"),
        Some(Carried::SixToFour(v4("192.0.2.1")))
    );
    assert_eq!(
        of("2001:0:4136:e378:0:5efe:3fff:fdd2"),
        Some(Carried::Teredo {
            server: v4("65.54.227.120"),
            client: v4("192.0.2.45"),
        })
    );
}

#[test]
fn an_address_that_carries_none_has_none() {
    for address in [
        "::",
        "::1",
        "2001:db8::1",
        "64:ff9b:1::192.0.2.1",
        "::fffe:192.0.2.1",
        "::ffff:1:192.0.2.1",
        "2001:1::1",
        "2003::1",
        "fe80::100:5efe:192.0.2.1",
        "fe80::5eff:192.0.2.1",
        "1::ffff:192.0.2.1",
    ] {
        assert_eq!(of(address), None, "{address}");
    }
}

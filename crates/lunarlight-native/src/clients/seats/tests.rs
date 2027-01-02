use super::*;

fn at(address: &str) -> IpAddr {
    address.parse().unwrap()
}

fn some(count: u32) -> NonZeroU32 {
    NonZeroU32::new(count).unwrap()
}

const NOW: Duration = Duration::ZERO;

#[test]
fn a_client_is_an_ipv4_address_or_a_network_of_ipv6_of_the_length_that_is_set() {
    let bounds = PerClient::new(some(1));
    let counted = |bounds: &PerClient, address| bounds.counted(at(address)).to_string();
    assert_eq!(counted(&bounds, "192.0.2.7"), "192.0.2.7/32");
    assert_eq!(counted(&bounds, "2001:db8:1:2::7"), "2001:db8:1:2::/64");
    let bounds = bounds.network(48).unwrap();
    assert_eq!(counted(&bounds, "2001:db8:1:2::7"), "2001:db8:1::/48");
    assert_eq!(counted(&bounds, "192.0.2.7"), "192.0.2.7/32");
    // An IPv4 client of a socket that speaks both is one client all the same.
    assert_eq!(counted(&bounds, "::ffff:192.0.2.7"), "192.0.2.7/32");
    let whole = bounds.network(128).unwrap();
    assert_eq!(counted(&whole, "2001:db8:1:2::7"), "2001:db8:1:2::7/128");
    // No address is longer than 128 bits, so a longer network is refused
    // where it is set, and the bounds are as they were.
    assert_eq!(bounds.network(129), None);
    assert_eq!(bounds.network(u8::MAX), None);
}

#[test]
fn each_bound_is_set_by_its_own_method_and_answered_by_another() {
    let bounds = PerClient::new(some(20))
        .places(some(6))
        .clients(some(3))
        .network(56)
        .unwrap();
    assert_eq!(
        (
            bounds.most_places().get(),
            bounds.network_bits(),
            bounds.most_clients().get()
        ),
        (6, 56, 3)
    );
}

#[test]
fn the_bounds_nobody_set_are_those_that_are_written() {
    let bounds = PerClient::new(some(20));
    assert_eq!(
        (
            bounds.most_places().get(),
            bounds.network_bits(),
            bounds.most_clients().get()
        ),
        (20, 64, 16_384)
    );
}

#[test]
fn a_client_holds_as_many_as_it_may_and_is_told_of_once() {
    let clients = Arc::new(Clients::new(PerClient::new(some(2))));
    let first = clients.seat(at("2001:db8::1"), NOW).unwrap();
    let second = clients.seat(at("2001:db8::2"), NOW).unwrap();
    let crowded = clients.seat(at("2001:db8::3"), NOW).unwrap_err();
    assert_eq!(crowded.client.to_string(), "2001:db8::/64");
    assert_eq!(crowded.full, Full::Client(some(2)));
    let line = |refused: u32| {
        format!(
            "a client was refused a place: {refused} since this was last said, the last 2001:db8::/64: it holds as many as one client may (2)"
        )
    };
    assert_eq!(crowded.line(), Some(line(1)));
    let again = clients.seat(at("2001:db8::3"), NOW).unwrap_err();
    assert_eq!((again.due, again.line()), (None, None), "it is said once");
    let _other = clients.seat(at("192.0.2.7"), NOW).unwrap();
    let later = clients.seat(at("2001:db8::3"), Seldom::EVERY).unwrap_err();
    assert_eq!(later.line(), Some(line(2)));
    drop(first);
    let third = clients.seat(at("2001:db8::3"), NOW).unwrap();
    assert!(clients.seat(at("2001:db8::4"), NOW).is_err());
    drop((second, third));
    let left = clients.holding.lock().unwrap().len();
    assert_eq!(left, 1, "a client that holds none is forgotten");
}

#[test]
fn no_more_clients_are_remembered_than_may_be() {
    let bounds = PerClient::new(some(2)).clients(some(1));
    let clients = Arc::new(Clients::new(bounds));
    let one = clients.seat(at("192.0.2.7"), NOW).unwrap();
    let crowded = clients.seat(at("192.0.2.8"), NOW).unwrap_err();
    assert_eq!(crowded.full, Full::Clients(some(1)));
    assert_eq!(
        crowded.line().as_deref(),
        Some(
            "a client was refused a place: 1 since this was last said, the last 192.0.2.8/32: as many clients as are remembered hold one (1)"
        )
    );
    assert_eq!(clients.holding.lock().unwrap().len(), 1);
    let again = clients.seat(at("192.0.2.7"), NOW).unwrap();
    drop((one, again));
    assert!(clients.seat(at("192.0.2.8"), NOW).is_ok());
}

#[test]
fn neither_the_clients_nor_a_seat_shows_an_address() {
    let clients = Arc::new(Clients::new(PerClient::new(some(1))));
    let seat = clients.seat(at("192.0.2.7"), NOW).unwrap();
    let shown = format!("{clients:?} {seat:?}");
    assert!(shown.contains("PerClient") && shown.contains("Seat"));
    assert!(!shown.contains("192"), "{shown}");
}

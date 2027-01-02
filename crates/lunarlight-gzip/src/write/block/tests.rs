use super::*;

/// A step of the symbol, what follows it and in how many bits.
const fn of(symbol: usize, extra: u16, bits: u8) -> Step {
    Step {
        symbol,
        extra,
        bits,
    }
}

#[test]
fn a_length_and_a_distance_are_the_last_symbol_at_or_below_them() {
    for (length, step_of) in [
        (3, of(0, 0, 0)),
        (10, of(7, 0, 0)),
        (11, of(8, 0, 1)),
        (12, of(8, 1, 1)),
        (13, of(9, 0, 1)),
        (257, of(27, 30, 5)),
        (258, of(28, 0, 0)),
    ] {
        assert_eq!(step(&LENGTHS, length), step_of, "{length}");
    }
    for (distance, step_of) in [
        (1, of(0, 0, 0)),
        (5, of(4, 0, 1)),
        (6, of(4, 1, 1)),
        (24_576, of(28, 8191, 13)),
        (32_768, of(29, 8191, 13)),
    ] {
        assert_eq!(step(&DISTANCES, distance), step_of, "{distance}");
    }
}

/// `length` said `times`.
fn run(length: u8, times: usize) -> Vec<Step> {
    runs(&vec![length; times])
}

#[test]
fn a_run_of_lengths_is_said_by_how_long_it_is() {
    let nothing = Step::alone(0);
    let two = Step::alone(2);
    assert_eq!(run(0, 2), [nothing; 2]);
    assert_eq!(run(0, 3), [of(17, 0, 3)]);
    assert_eq!(run(0, 10), [of(17, 7, 3)]);
    assert_eq!(run(0, 11), [of(18, 0, 7)]);
    assert_eq!(run(0, 138), [of(18, 127, 7)]);
    assert_eq!(run(0, 139), [of(18, 127, 7), nothing]);
    assert_eq!(run(0, 141), [of(18, 127, 7), of(17, 0, 3)]);
    // Any other is said once, and then again.
    assert_eq!(run(2, 1), [two]);
    assert_eq!(run(2, 3), [two; 3]);
    assert_eq!(run(2, 4), [two, of(16, 0, 2)]);
    assert_eq!(run(2, 7), [two, of(16, 3, 2)]);
    assert_eq!(run(2, 8), [two, of(16, 3, 2), two]);
    assert_eq!(
        runs(&[0, 0, 0, 2, 2, 5]),
        [of(17, 0, 3), two, two, Step::alone(5)]
    );
}

#[test]
fn no_length_after_the_last_is_written_but_the_fewest_there_are() {
    assert_eq!(written(&[1, 0, 2, 0], 1), 3);
    assert_eq!(written(&[0, 0, 0], 1), 1);
    assert_eq!(written(&[1, 2], 1), 2);
    assert_eq!(written(&[1, 0, 0, 0], 2), 2);
}

#[test]
fn a_code_costs_each_symbol_as_often_as_it_occurs() {
    assert_eq!(bits(&[3, 0, 2], &[2, 9, 5]), 16);
}

/// The type of the block `bytes` are written as, and how many bytes that
/// is.
fn made(bytes: &[u8]) -> (u8, usize) {
    let mut put = Put::after(&[]);
    write(&mut put, &mut Places::new(), bytes, 0, true);
    put.align();
    let made = put.ready();
    assert_eq!(made[0] & 1, 1);
    ((made[0] >> 1) & 3, made.len())
}

#[test]
fn a_block_is_written_the_way_that_is_the_fewest_bits() {
    assert_eq!(made(b""), (1, 2));
    assert_eq!(made(b"hello"), (1, 7));
    let every: Vec<u8> = (0..=255).collect();
    assert_eq!(made(&every), (0, 261));
    let digits: Vec<u8> = (0..500_u32)
        .flat_map(|number| (number * number).to_string().into_bytes())
        .collect();
    assert_eq!(made(&digits).0, 2);
}

#[test]
fn a_block_is_stored_from_where_the_known_code_is_as_many_bits() {
    // Each of these bytes is nine bits in the known code, one more than it
    // is stored in: 31 of them are one bit fewer than the 42 a stored block
    // is beside its bytes, and 32 of them as many.
    let spread = |many: u8| (0..many).map(|at| 144 + 3 * at).collect::<Vec<u8>>();
    assert_eq!(made(&spread(31)), (1, 37));
    assert_eq!(made(&spread(32)), (0, 37));
}

#[test]
fn a_header_s_bits_are_as_many_as_it_says() {
    let mut literals = vec![0; MOST_LITERALS];
    for (symbol, length) in [(65, 2), (66, 2), (67, 2), (256, 3), (257, 3)] {
        literals[symbol] = length;
    }
    for distances in [vec![0; MOST_DISTANCES], vec![1, 0, 0, 1, 0]] {
        let header = Header::new(&literals, &distances);
        // Eight times over, it is as many bytes as once it is bits.
        let mut put = Put::after(&[]);
        for _ in 0..8 {
            header.put(&mut put);
        }
        assert_eq!(put.ready().len(), header.bits);
    }
}

use super::*;

/// An Argon2id hash of `correct horse battery staple` at 64 KiB, one pass
/// and one lane, salted with the bytes 0 to 15, as OpenSSL and libsodium
/// make it.
const ARGON2ID: &str = "$argon2id$v=19$m=64,t=1,p=1$AAECAwQFBgcICQoLDA0ODw$ktxdZwGWI4aL3geSdeUi9LfoIT00FO2Fy8KsikERcog";

/// A bcrypt hash of the same password at cost 4, with the same salt, as
/// PHP's `crypt` makes it.
const BCRYPT: &str = "$2b$04$..CA.uOD/eaGAOmJB.yMBuaOWmnNUFfwORoH..MfuhEhaBiFsYEfG";

/// A Qt hash of the same password at one iteration, as Python's `hashlib`
/// makes it.
const QT: &str = "@ByteArray(AAECAwQFBgcICQoLDA0ODw==:vWY1KeYt6CESY1g4rjqVChENAk/7MRUScd382RB9VrFpm7dVlyQXjex35hAL+lqC1DvAcA4iJHRrgv0VdWmc6Q==)";

#[test]
fn each_form_is_read_with_how_it_was_made_and_written_back_as_it_was_read() {
    let cases = [
        (
            ARGON2ID,
            Hashing::Argon2id {
                memory: 64,
                passes: 1,
                lanes: 1,
            },
        ),
        (BCRYPT, Hashing::Bcrypt { cost: 4 }),
        (
            QT,
            Hashing::QtPbkdf2Sha512 {
                iterations: 100_000,
            },
        ),
    ];
    for (written, hashing) in cases {
        let read = PasswordHash::read(written).unwrap();
        assert_eq!(read.hashing(), hashing);
        assert_eq!(read.written().expose(), written);
    }
}

#[test]
fn a_bcrypt_hash_keeps_the_letter_of_its_version() {
    for letter in ['a', 'y'] {
        let written = format!("$2{letter}{}", &BCRYPT[3..]);
        assert_eq!(
            PasswordHash::read(&written).unwrap().written().expose(),
            &written
        );
    }
    assert_eq!(
        PasswordHash::read(&format!("$2x{}", &BCRYPT[3..])),
        Err(PasswordError::Unsupported)
    );
}

#[test]
fn a_hash_shows_how_it_was_made_and_nothing_of_its_bytes() {
    let read = PasswordHash::read(BCRYPT).unwrap();
    let shown = format!("{read:?}");
    assert_eq!(shown, "PasswordHash { hashing: Bcrypt { cost: 4 }, .. }");
    assert_eq!(read.written().to_string(), "[REDACTED]");
}

#[test]
fn what_is_no_form_or_another_variant_is_refused_by_name() {
    let body = &ARGON2ID["$argon2id$v=19$m=64,t=1,p=1$".len()..];
    let cases = [
        (String::new(), PasswordError::Malformed),
        ("x".repeat(MOST_WRITTEN_BYTES + 1), PasswordError::Malformed),
        // A text of the most bytes is read on.
        (
            format!("$argon2i${}", "x".repeat(MOST_WRITTEN_BYTES - 9)),
            PasswordError::Unsupported,
        ),
        (
            format!("$argon2i$v=19$m=64,t=1,p=1${body}"),
            PasswordError::Unsupported,
        ),
        (
            format!("$argon2id$v=16$m=64,t=1,p=1${body}"),
            PasswordError::Unsupported,
        ),
        (
            format!("$argon2id$m=64,t=1,p=1${body}"),
            PasswordError::Unsupported,
        ),
        (
            format!("$argon2id$v=19$m=64,t=1,p=1,data=AA${body}"),
            PasswordError::Unsupported,
        ),
        // A fourth parameter that is neither a key id nor associated data
        // is no form's.
        (
            format!("$argon2id$v=19$m=64,t=1,p=1,x=AA${body}"),
            PasswordError::Malformed,
        ),
        (
            format!("$argon2id$v=19$m=64,t=1,p=1,keyid=AA,x=AA${body}"),
            PasswordError::Malformed,
        ),
        (
            format!("$argon2id$v=19$m=064,t=1,p=1${body}"),
            PasswordError::Malformed,
        ),
        (
            format!("$argon2id$v=19$t=1,m=64,p=1${body}"),
            PasswordError::Malformed,
        ),
        (
            format!("$argon2id$v=19$m=64,t=1${body}"),
            PasswordError::Malformed,
        ),
        (
            format!("$argon2id$v=19$m=8,t=1,p=2${body}"),
            PasswordError::Invalid,
        ),
        (
            format!("$argon2id$v=19$m=64,t=0,p=1${body}"),
            PasswordError::Invalid,
        ),
        (
            format!("$argon2id$v=19$m=262145,t=1,p=1${body}"),
            PasswordError::TooCostly,
        ),
        (
            format!("$argon2id$x=19$m=64,t=1,p=1${body}"),
            PasswordError::Malformed,
        ),
        (
            format!("$argon2id$v=1a$m=64,t=1,p=1${body}"),
            PasswordError::Malformed,
        ),
        (format!("$2b$0x{}", &BCRYPT[6..]), PasswordError::Malformed),
        // A cost that no `$` opens, or that none closes.
        (format!("$2b+04{}", &BCRYPT[6..]), PasswordError::Malformed),
        (format!("$2b$04+{}", &BCRYPT[7..]), PasswordError::Malformed),
        (format!("$2b$03{}", &BCRYPT[6..]), PasswordError::Invalid),
        (format!("$2b$17{}", &BCRYPT[6..]), PasswordError::TooCostly),
        (BCRYPT[..59].to_owned(), PasswordError::Malformed),
        (format!("{QT}x"), PasswordError::Malformed),
    ];
    for (written, error) in cases {
        assert_eq!(PasswordHash::read(&written), Err(error), "{written}");
    }
}

#[test]
fn a_caller_moves_each_bound_and_the_iterations_of_a_qt_hash() {
    let lowered = Limits::new().memory(63).passes(0).lanes(0).cost(3);
    assert_eq!(lowered.most_memory(), 63);
    assert_eq!(lowered.most_passes(), 0);
    assert_eq!(lowered.most_lanes(), 0);
    assert_eq!(lowered.most_cost(), 3);
    assert_eq!(
        PasswordHash::read_within(ARGON2ID, &lowered, QT_ITERATIONS),
        Err(PasswordError::TooCostly)
    );
    assert_eq!(
        PasswordHash::read_within(BCRYPT, &lowered, QT_ITERATIONS),
        Err(PasswordError::TooCostly)
    );
    assert_eq!(
        PasswordHash::read_within(QT, &lowered, 1).map(|read| read.hashing()),
        Ok(Hashing::QtPbkdf2Sha512 { iterations: 1 })
    );
    assert_eq!(
        PasswordHash::read_within(QT, &Limits::new(), 0),
        Err(PasswordError::Invalid)
    );
    assert_eq!(
        PasswordHash::read(QT).map(|read| read.hashing()),
        Ok(Hashing::QT_PBKDF2_SHA512)
    );
    assert_eq!(Limits::default(), Limits::new());
}

#[test]
fn each_hashing_and_each_refusal_has_its_name() {
    assert_eq!(Hashing::ARGON2ID.name(), "argon2id");
    assert_eq!(Hashing::BCRYPT.name(), "bcrypt");
    assert_eq!(Hashing::QT_PBKDF2_SHA512.name(), "qt-pbkdf2-sha512");
    let kinds = [
        (PasswordError::Malformed, "malformed"),
        (PasswordError::Unsupported, "unsupported"),
        (PasswordError::TooCostly, "too_costly"),
        (PasswordError::Invalid, "invalid"),
        (PasswordError::BelowFloor, "below_floor"),
        (PasswordError::TooLong, "too_long"),
        (PasswordError::NulByte, "nul_byte"),
        (PasswordError::Unsalted, "unsalted"),
    ];
    for (error, kind) in kinds {
        assert_eq!(error.kind(), kind);
        assert_ne!(error.to_string(), "");
        assert_eq!(
            lunarlight_said::Says::said(&error).id(),
            format!("crypto.password.{kind}")
        );
    }
}

#[cfg(feature = "password")]
mod made {
    use lunarlight_testkit::FakeRandom;

    use super::*;

    fn password() -> Secret<String> {
        Secret::new("correct horse battery staple".to_owned())
    }

    #[test]
    fn each_form_checks_the_password_it_was_made_of_and_no_other() {
        for written in [ARGON2ID, BCRYPT] {
            let read = PasswordHash::read(written).unwrap();
            assert!(read.verifies(&password()), "{written}");
            assert!(!read.verifies(&Secret::new("correct horse battery staple.".to_owned())));
        }
        let qt = PasswordHash::read_within(QT, &Limits::new(), 1).unwrap();
        assert!(qt.verifies(&password()));
        assert!(!PasswordHash::read(QT).unwrap().verifies(&password()));
    }

    #[test]
    fn a_hash_made_with_a_salt_is_the_one_another_program_makes() {
        let salt: Vec<u8> = (0..16).collect();
        let cases = [
            (
                Hashing::Argon2id {
                    memory: 64,
                    passes: 1,
                    lanes: 1,
                },
                ARGON2ID,
            ),
            (Hashing::Bcrypt { cost: 4 }, BCRYPT),
            (Hashing::QtPbkdf2Sha512 { iterations: 1 }, QT),
        ];
        for (hashing, written) in cases {
            let made = PasswordHash::salted(hashing.below_floor(), &password(), &salt).unwrap();
            assert_eq!(made.written().expose(), written);
        }
    }

    #[test]
    fn a_hash_is_salted_with_what_the_source_draws_and_none_without_it() {
        let hashing = Hashing::QtPbkdf2Sha512 { iterations: 1 }.below_floor();
        let drawn = FakeRandom::of((0..16).collect::<Vec<u8>>());
        let made = PasswordHash::make(hashing, &password(), &drawn).unwrap();
        assert_eq!(made.written().expose(), QT);
        assert_eq!(
            PasswordHash::make(hashing, &password(), &FakeRandom::of(Vec::new())),
            Err(PasswordError::Unsalted)
        );
    }

    #[test]
    fn bcrypt_makes_no_hash_of_a_part_of_a_password() {
        let salt = [0; SALT_LENGTH];
        let long = Secret::new("a".repeat(MOST_BCRYPT_BYTES + 1));
        assert_eq!(
            PasswordHash::salted(Hashing::BCRYPT, &long, &salt),
            Err(PasswordError::TooLong)
        );
        let nul = Secret::new("pass\0word".to_owned());
        assert_eq!(
            PasswordHash::salted(Hashing::BCRYPT, &nul, &salt),
            Err(PasswordError::NulByte)
        );
        let read = PasswordHash::read(BCRYPT).unwrap();
        assert!(!read.verifies(&Secret::new("correct horse battery staple\0".to_owned())));
    }

    #[test]
    fn no_hash_is_made_with_parameters_or_a_salt_its_form_does_not_take() {
        let cases = [
            (
                Hashing::Argon2id {
                    memory: 15,
                    passes: 1,
                    lanes: 2,
                },
                16,
            ),
            (Hashing::Bcrypt { cost: 3 }, 16),
            (Hashing::Bcrypt { cost: 4 }, 15),
            (Hashing::QtPbkdf2Sha512 { iterations: 0 }, 16),
            (Hashing::QT_PBKDF2_SHA512, 7),
            (Hashing::ARGON2ID, MOST_SALT_BYTES + 1),
        ];
        for (hashing, salt) in cases {
            assert_eq!(
                PasswordHash::salted(hashing, &password(), &vec![0; salt]),
                Err(PasswordError::Invalid),
                "{hashing:?} with {salt}"
            );
        }
    }

    #[test]
    fn a_hash_is_made_at_the_floor_and_refused_below_it() {
        let salt = [0; SALT_LENGTH];
        let at = Hashing::QtPbkdf2Sha512 {
            iterations: FLOOR_QT_ITERATIONS,
        };
        assert!(PasswordHash::salted(at, &password(), &salt).is_ok());
        let below = [
            Hashing::Argon2id {
                memory: 7_167,
                passes: 5,
                lanes: 1,
            },
            Hashing::Bcrypt {
                cost: FLOOR_BCRYPT_COST - 1,
            },
            Hashing::QtPbkdf2Sha512 {
                iterations: FLOOR_QT_ITERATIONS - 1,
            },
        ];
        for hashing in below {
            assert_eq!(
                PasswordHash::salted(hashing, &password(), &salt),
                Err(PasswordError::BelowFloor),
                "{hashing:?}"
            );
            assert_eq!(
                PasswordHash::make(hashing, &password(), &FakeRandom::of(vec![0; 16])),
                Err(PasswordError::BelowFloor),
                "{hashing:?}"
            );
        }
        let cheap = Hashing::QtPbkdf2Sha512 { iterations: 1 };
        assert!(PasswordHash::salted(cheap.below_floor(), &password(), &salt).is_ok());
    }

    #[test]
    fn what_no_hash_is_made_with_is_refused_before_the_floor() {
        let long = Secret::new("a".repeat(MOST_BCRYPT_BYTES + 1));
        let bcrypt = Hashing::Bcrypt { cost: 4 };
        assert_eq!(
            PasswordHash::salted(bcrypt, &long, &[0; SALT_LENGTH]),
            Err(PasswordError::TooLong)
        );
        assert_eq!(
            PasswordHash::salted(bcrypt, &password(), &[0; 15]),
            Err(PasswordError::Invalid)
        );
        assert_eq!(
            PasswordHash::salted(
                Hashing::Bcrypt { cost: 3 }.below_floor(),
                &password(),
                &[0; 16]
            ),
            Err(PasswordError::Invalid)
        );
    }

    #[test]
    fn the_floor_is_the_work_of_argon2id_the_cost_of_bcrypt_and_the_iterations_of_qt() {
        let argon2id = |memory, passes| Hashing::Argon2id {
            memory,
            passes,
            lanes: 1,
        };
        let cases = [
            (argon2id(7_168, 5), true),
            (argon2id(7_167, 5), false),
            (argon2id(7_168, 4), false),
            (argon2id(35_840, 1), true),
            (argon2id(35_839, 1), false),
            (argon2id(19_456, 2), true),
            (argon2id(u32::MAX, u32::MAX), true),
            (Hashing::BCRYPT, true),
            (Hashing::Bcrypt { cost: 9 }, false),
            (Hashing::Bcrypt { cost: 31 }, true),
            (Hashing::QT_PBKDF2_SHA512, true),
            (Hashing::QtPbkdf2Sha512 { iterations: 10_000 }, true),
            (Hashing::QtPbkdf2Sha512 { iterations: 9_999 }, false),
        ];
        for (hashing, meets) in cases {
            assert_eq!(hashing.meets_floor(), meets, "{hashing:?}");
        }
        assert!(Hashing::ARGON2ID.meets_floor());
    }

    #[test]
    fn a_hashing_is_held_to_the_floor_unless_it_is_made_below_it() {
        let making = Making::from(Hashing::BCRYPT);
        assert!(making.floored());
        assert_eq!(making.hashing(), Hashing::BCRYPT);
        let below = Hashing::BCRYPT.below_floor();
        assert!(!below.floored());
        assert_eq!(below.hashing(), Hashing::BCRYPT);
        let says = PasswordError::BelowFloor.to_string();
        for floor in [
            FLOOR_ARGON2_WORK.to_string(),
            FLOOR_BCRYPT_COST.to_string(),
            FLOOR_QT_ITERATIONS.to_string(),
        ] {
            assert!(says.contains(&floor), "{says}");
        }
    }
}

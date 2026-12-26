use super::*;

#[test]
fn each_version_is_written_as_one_published_and_read_by_its_first_two_numbers() {
    assert_eq!(Version::ALL.map(Version::as_str), ["3.1.1", "3.2.1"]);
    for version in Version::ALL {
        assert_eq!(Version::read(version.as_str()), Some(version));
    }
    assert_eq!(Version::read("3.1.0"), Some(Version::V3_1));
    assert_eq!(Version::read("3.2.0"), Some(Version::V3_2));
    for other in ["", "3.0.3", "3.1", "3.2", "3.20.0", "3.3.0", "2.0"] {
        assert_eq!(Version::read(other), None, "{other}");
    }
}

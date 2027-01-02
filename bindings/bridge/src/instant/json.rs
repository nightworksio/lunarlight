//! How JSON writes an instant.

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{Instant, UNHELD};
use crate::object::Object;

/// The object an instant is, and nothing beside its one count.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Written {
    milliseconds: i64,
}

impl<'de> Deserialize<'de> for Instant {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Object(Written { milliseconds }) = Object::deserialize(deserializer)?;
        Self::of(milliseconds).map_err(|_| D::Error::custom(UNHELD))
    }
}

impl Serialize for Instant {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let milliseconds = self.milliseconds();
        Written { milliseconds }.serialize(serializer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::failure::{Failure, read};

    #[test]
    fn an_instant_is_an_object_of_whole_milliseconds() {
        let held = Instant::of(1_800_000_000_500).unwrap();
        let json = r#"{"milliseconds":1800000000500}"#;
        assert_eq!(held.json(), json);
        assert_eq!(read(json), Ok(held));
        let (first, last) = (Instant::FIRST, Instant::LAST);
        assert_eq!(read(&first.json()), Ok(first));
        assert_eq!(read(&last.json()), Ok(last));
        for wrong in [
            "1800000000",
            "1800000000500",
            "1800000000500.0",
            "null",
            r#""2027-01-15T08:00:00Z""#,
            "[1800000000500]",
            "{}",
            r#"{"milliseconds":null}"#,
            r#"{"milliseconds":"1800000000500"}"#,
            r#"{"milliseconds":1800000000500.0}"#,
            r#"{"milliseconds":1,"seconds":1}"#,
            r#"{"milliseconds":1,"milliseconds":1}"#,
            r#"{"milliseconds":-377705023201001}"#,
            r#"{"milliseconds":253402207201000}"#,
        ] {
            let refused = read::<Instant>(wrong).unwrap_err();
            assert_eq!(refused.kind, Failure::REQUEST, "{wrong}");
        }
    }
}

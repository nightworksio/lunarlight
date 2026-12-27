//! How a value that JSON holds another way than its WIT type does is
//! written and read, each a module serde's `with` names. `bound.rs` says
//! where each is used.

/// A list of a name and a value, as an object: WIT has no map every host
/// takes. A name that is there twice is refused, as an object would keep one
/// of its values, and a rule given as the other would be held to nothing.
pub(crate) mod pairs {
    use std::collections::{BTreeMap, BTreeSet};

    use serde::{Deserialize, Deserializer, Serialize, Serializer, ser::Error};

    pub(crate) fn serialize<T: Serialize, S: Serializer>(
        pairs: &[(String, T)],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let mut names = BTreeSet::new();
        if !pairs.iter().all(|(name, _)| names.insert(name)) {
            return Err(Error::custom("a name is given twice"));
        }
        serializer.collect_map(pairs.iter().map(|(name, value)| (name, value)))
    }

    pub(crate) fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<(String, T)>, D::Error> {
        let named = BTreeMap::deserialize(deserializer)?;
        Ok(named.into_iter().collect())
    }
}

/// A secret where the JSON names one as `{ "secret": <place> }`.
pub(crate) mod place {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    /// A secret, under the name its place has.
    #[derive(Serialize, Deserialize)]
    pub(super) struct Placed<T> {
        #[serde(rename = "secret")]
        pub(super) lent: T,
    }

    pub(crate) fn serialize<T: Serialize, S: Serializer>(
        secret: &T,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        Placed { lent: secret }.serialize(serializer)
    }

    pub(crate) fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<T, D::Error> {
        Placed::deserialize(deserializer).map(|placed| placed.lent)
    }
}

/// A secret that may be left out, as [`place`] writes one.
pub(crate) mod maybe_place {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::place::Placed;

    /// `secret` is an option, read as the one item or none it is.
    pub(crate) fn serialize<'a, T, O, S>(secret: &'a O, serializer: S) -> Result<S::Ok, S::Error>
    where
        T: Serialize + 'a,
        &'a O: IntoIterator<Item = &'a T>,
        S: Serializer,
    {
        let placed = secret.into_iter().next().map(|lent| Placed { lent });
        placed.serialize(serializer)
    }

    pub(crate) fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<T>, D::Error> {
        let placed = Option::<Placed<T>>::deserialize(deserializer)?;
        Ok(placed.map(|placed| placed.lent))
    }
}

/// The JSON text of any value, as the value. One that is no JSON is
/// refused, and nothing of it is quoted.
pub(crate) mod document {
    use serde::{Deserialize, Deserializer, Serialize, Serializer, ser::Error};
    use serde_json::Value;

    pub(crate) fn serialize<S: Serializer>(text: &str, serializer: S) -> Result<S::Ok, S::Error> {
        let value: Value =
            serde_json::from_str(text).map_err(|_| Error::custom("a document is not JSON"))?;
        value.serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<String, D::Error> {
        Value::deserialize(deserializer).map(|value| value.to_string())
    }
}

/// Bytes, as base64.
pub(crate) mod encoded {
    use lunarlight_encoding::{decode_base64, encode_base64};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub(crate) fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&encode_base64(bytes))
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(deserializer)?;
        decode_base64(&text).ok_or_else(|| Error::custom("the bytes are not base64"))
    }
}

/// A body that may not be there: bytes, which JSON holds as a text or in
/// base64.
pub(crate) mod body {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    /// A body as JSON holds it.
    #[derive(Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Form {
        Text(String),
        #[serde(with = "super::encoded")]
        Base64(Vec<u8>),
    }

    /// `body` is an option, read as the one item or none it is.
    pub(crate) fn serialize<'a, O, S>(body: &'a O, serializer: S) -> Result<S::Ok, S::Error>
    where
        &'a O: IntoIterator<Item = &'a Vec<u8>>,
        S: Serializer,
    {
        let body = body.into_iter().next().cloned();
        body.map(Form::Base64).serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Vec<u8>>, D::Error> {
        let form = Option::<Form>::deserialize(deserializer)?;
        Ok(form.map(|form| match form {
            Form::Text(text) => text.into_bytes(),
            Form::Base64(bytes) => bytes,
        }))
    }
}

/// A number as MF2 writes one, under `number`, so its spelling is kept.
pub(crate) mod number {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub(crate) fn serialize<S: Serializer>(number: &str, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map([("number", number)])
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<String, D::Error> {
        // Of a struct serde would take a list of its fields too, and so a list
        // of one text for a number.
        let mut written = BTreeMap::<String, String>::deserialize(deserializer)?;
        let number = written.remove("number").filter(|_| written.is_empty());
        number.ok_or_else(|| D::Error::custom("a number is written by its name alone"))
    }
}

/// A bound that may be left out. One that is no finite number is refused:
/// JSON has none, and it would be read as a bound left out.
pub(crate) mod maybe_finite {
    use serde::{Deserialize, Deserializer, Serialize, Serializer, ser::Error};

    /// `bound` is an option, read as the one item or none it is.
    pub(crate) fn serialize<'a, O, S>(bound: &'a O, serializer: S) -> Result<S::Ok, S::Error>
    where
        &'a O: IntoIterator<Item = &'a f64>,
        S: Serializer,
    {
        let bound = bound.into_iter().next();
        if bound.is_some_and(|bound| !bound.is_finite()) {
            return Err(Error::custom("a bound is not a finite number"));
        }
        bound.serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<f64>, D::Error> {
        Option::deserialize(deserializer)
    }
}

/// A double, by its name where JSON has no number for it.
pub(crate) mod double {
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    /// A double as JSON holds it.
    #[derive(Serialize, Deserialize)]
    #[serde(untagged)]
    pub(super) enum Form {
        Number(f64),
        Named(String),
    }

    impl From<f64> for Form {
        fn from(double: f64) -> Self {
            if double.is_finite() {
                Self::Number(double)
            } else if double.is_nan() {
                Self::Named("NaN".to_owned())
            } else if double.is_sign_negative() {
                Self::Named("-Infinity".to_owned())
            } else {
                Self::Named("Infinity".to_owned())
            }
        }
    }

    impl Form {
        /// The double it holds. Rust reads the three names as they are.
        pub(super) fn read<E: Error>(self) -> Result<f64, E> {
            match self {
                Self::Number(double) => Ok(double),
                Self::Named(name) => name
                    .parse()
                    .map_err(|_| Error::custom("a double is a number or the name of one")),
            }
        }
    }

    pub(crate) fn serialize<S: Serializer>(double: &f64, serializer: S) -> Result<S::Ok, S::Error> {
        Form::from(*double).serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
        Form::deserialize(deserializer)?.read()
    }
}

/// A list of doubles, each as [`double`] writes one.
pub(crate) mod doubles {
    use serde::{Deserialize, Deserializer, Serializer};

    use super::double::Form;

    pub(crate) fn serialize<S: Serializer>(
        doubles: &[f64],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(doubles.iter().copied().map(Form::from))
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<f64>, D::Error> {
        let forms = Vec::<Form>::deserialize(deserializer)?;
        forms.into_iter().map(Form::read).collect()
    }
}

/// A position or a length, as its decimal digits: one may be past what a
/// double holds, which is how a reader of JSON may take a number.
pub(crate) mod decimal {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub(crate) fn serialize<S: Serializer>(
        position: &u64,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_str(position)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
        let digits = String::deserialize(deserializer)?;
        digits
            .parse()
            .map_err(|_| Error::custom("a position is a whole number"))
    }
}

/// The same, where there may be none.
pub(crate) mod maybe_decimal {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    /// A position, as [`decimal`](super::decimal) writes one.
    #[derive(Serialize, Deserialize)]
    struct Digits(#[serde(with = "super::decimal")] u64);

    /// `position` is an option, read as the one item or none it is.
    pub(crate) fn serialize<'a, O, S>(position: &'a O, serializer: S) -> Result<S::Ok, S::Error>
    where
        &'a O: IntoIterator<Item = &'a u64>,
        S: Serializer,
    {
        let position = position.into_iter().next().copied();
        position.map(Digits).serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<u64>, D::Error> {
        let position = Option::<Digits>::deserialize(deserializer)?;
        Ok(position.map(|Digits(position)| position))
    }
}

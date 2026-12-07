//! An activity, read for who sent it and what it is about.

use lunarlight_json::{Node, Value};

use crate::error::{Error, Kind};
use crate::read::{Rules, reference, required, streams, text};

/// What an activity is about: an id alone, or an object it carries, read
/// one level deep, as an `Undo` carries the `Follow` it undoes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Object {
    id: Option<String>,
    kind: Option<String>,
    actor: Option<String>,
    about: Option<String>,
}

impl Object {
    /// Its id, where it has one.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// Its type, where it is carried and has one.
    #[must_use]
    pub fn kind(&self) -> Option<&str> {
        self.kind.as_deref()
    }

    /// The actor it names, where it is carried and names one.
    #[must_use]
    pub fn actor(&self) -> Option<&str> {
        self.actor.as_deref()
    }

    /// The id of what it is about in turn, where it is carried and names
    /// one.
    #[must_use]
    pub fn object(&self) -> Option<&str> {
        self.about.as_deref()
    }

    /// What `node` is: an id, or an object carried.
    fn read(node: Node<'_>) -> Result<Self, Error> {
        let owned = |found: Option<&str>| found.map(str::to_owned);
        match node.value() {
            Value::String(id) => Ok(Self {
                id: Some(id.to_owned()),
                ..Self::default()
            }),
            Value::Object(_) => Ok(Self {
                id: owned(text(node, "id")?),
                kind: owned(text(node, "type")?),
                actor: owned(reference(node, "actor")?),
                about: owned(reference(node, "object")?),
            }),
            _ => Err(Kind::Shape.into()),
        }
    }
}

/// An activity: its type, its own id where it has one, the actor that
/// sends it, and what it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    kind: String,
    id: Option<String>,
    actor: String,
    object: Option<Object>,
}

impl Activity {
    /// The activity `body` is, read within `rules`.
    ///
    /// Its actor and its id are taken only as strings: an activity whose
    /// actor is an object carries a description of that actor, which no
    /// signature over the activity makes true.
    ///
    /// # Errors
    ///
    /// The document cannot be read, has no type or actor, or a member read
    /// is not of its type.
    pub fn read(body: &[u8], rules: &Rules) -> Result<Self, Error> {
        let document = streams(body, rules)?;
        let root = document.root();
        Ok(Self {
            kind: required(root, "type")?.to_owned(),
            id: text(root, "id")?.map(str::to_owned),
            actor: required(root, "actor")?.to_owned(),
            object: crate::read::member(root, "object")
                .map(Object::read)
                .transpose()?,
        })
    }

    /// Its type, such as `Create`, `Follow` or `Undo`.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// Its own id, where it has one.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// The id of the actor that sends it.
    #[must_use]
    pub fn actor(&self) -> &str {
        &self.actor
    }

    /// What it is about, where it names anything.
    #[must_use]
    pub const fn object(&self) -> Option<&Object> {
        self.object.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: &str = "https://social.example/users/ana";

    fn read(text: &str) -> Result<Activity, &'static str> {
        Activity::read(text.as_bytes(), &Rules::new()).map_err(|error| error.kind())
    }

    fn streamed(members: &str) -> String {
        format!(r#"{{"@context":"https://www.w3.org/ns/activitystreams",{members}}}"#)
    }

    #[test]
    fn an_activity_names_its_actor_and_its_own_id_as_strings_alone() {
        let follow = read(&streamed(&format!(
            r#""type":"Follow","actor":"{ANA}","id":"https://social.example/f/1","object":"https://other.example/users/bo""#
        )))
        .unwrap();
        assert_eq!(follow.kind(), "Follow");
        assert_eq!(follow.actor(), ANA);
        assert_eq!(follow.id(), Some("https://social.example/f/1"));
        let object = follow.object().unwrap();
        assert_eq!(object.id(), Some("https://other.example/users/bo"));
        assert_eq!(
            (object.kind(), object.actor(), object.object()),
            (None, None, None)
        );
        let bare = read(&streamed(&format!(r#""type":"Delete","actor":"{ANA}""#))).unwrap();
        assert_eq!((bare.id(), bare.object()), (None, None));
        for wrong in [
            format!(r#""type":"Follow","actor":{{"id":"{ANA}"}}"#),
            format!(
                r#""type":"Follow","actor":"{ANA}","id":{{"id":"https://victim.example/n/1"}}"#
            ),
            format!(r#""type":"Follow","actor":"{ANA}","id":["https://victim.example/n/1"]"#),
            format!(r#""type":"Follow","actor":"{ANA}","id":1"#),
            format!(r#""type":["Follow"],"actor":"{ANA}""#),
            format!(r#""type":"Follow","actor":"{ANA}","object":1"#),
        ] {
            assert_eq!(read(&streamed(&wrong)).map(drop), Err("shape"), "{wrong}");
        }
        assert_eq!(
            read(&streamed(r#""type":"Follow""#)).map(drop),
            Err("missing")
        );
        assert_eq!(
            read(&streamed(&format!(r#""actor":"{ANA}""#))).map(drop),
            Err("missing")
        );
        assert_eq!(read("not json").map(drop), Err("not_json"));
    }

    #[test]
    fn an_undo_carries_the_follow_it_undoes() {
        let undo = read(&streamed(&format!(
            r#""type":"Undo","actor":"{ANA}","object":{{"id":"https://social.example/f/1","type":"Follow","actor":{{"id":"{ANA}"}},"object":"https://other.example/users/bo"}}"#
        )))
        .unwrap();
        let follow = undo.object().unwrap();
        assert_eq!(follow.id(), Some("https://social.example/f/1"));
        assert_eq!(follow.kind(), Some("Follow"));
        assert_eq!(follow.actor(), Some(ANA));
        assert_eq!(follow.object(), Some("https://other.example/users/bo"));
    }
}

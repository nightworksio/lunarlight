//! What a Worker's workflows hold in Cloudflare's Workflows, apart from the
//! runtime: an instance's id there, its input and a step's value read back
//! from text, and where an instance stands by the status the platform
//! gives it.
//!
//! Bytes the platform keeps are written as text a character for each byte,
//! as `lunarlight-http`'s `isomorphic` writes a header's value for Fetch,
//! since the platform keeps text whole and bytes as it chooses.

use lunarlight_moth_workflow::{InstanceId, Status, WorkflowName};
use lunarlight_secret::withheld::Quoted;

/// The id of the instance `id` of `workflow` in Cloudflare's Workflows,
/// where one Workflow holds every workflow of the application: the two
/// joined by `_`, which no workflow's name holds, so that it is read back
/// at the first one. It is 97 characters at most, of the 100 an id may
/// have there, and begins with a letter or a digit, as one must.
pub(crate) fn platform_id(workflow: &WorkflowName, id: &InstanceId) -> String {
    format!("{workflow}_{id}")
}

/// The bytes of `text`, a byte for each of its characters, or `None` where
/// one of them is past what a byte holds, as no text this host wrote is:
/// how a header's value Fetch holds is read, and a step's value.
pub(crate) fn bytes(text: &str) -> Option<Vec<u8>> {
    text.chars()
        .map(|character| u8::try_from(u32::from(character)).ok())
        .collect()
}

/// Where an instance stands, by the `status` the platform gives it and the
/// message of its error, or `None` for a status this host does not know.
///
/// An instance queued, running, or on its way to a pause it was asked for
/// runs; one that waits for a sleep or an event waits.
pub(crate) fn status(status: &str, error: Option<String>) -> Option<Status> {
    Some(match status {
        "queued" | "running" | "waitingForPause" => Status::Running,
        "waiting" => Status::Waiting,
        "paused" => Status::Paused,
        "complete" => Status::Done,
        "errored" => Status::Failed(Quoted::new(error.unwrap_or_default())),
        "terminated" => Status::Ended,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_instance_is_known_by_its_workflow_and_its_id_joined_by_an_underscore() {
        let workflow = WorkflowName::new("orders").unwrap();
        let id = InstanceId::new("o_1-a").unwrap();
        assert_eq!(platform_id(&workflow, &id), "orders_o_1-a");
        let longest = "a".repeat(lunarlight_moth_workflow::MOST_NAME_BYTES);
        let longest_id = "b".repeat(lunarlight_moth_workflow::MOST_ID_BYTES);
        let joined = platform_id(
            &WorkflowName::new(&longest).unwrap(),
            &InstanceId::new(&longest_id).unwrap(),
        );
        assert!(joined.len() <= 100, "{}", joined.len());
    }

    #[test]
    fn bytes_are_carried_as_text_a_character_for_each() {
        let every: Vec<u8> = (0..=u8::MAX).collect();
        let carried = lunarlight_http::isomorphic(&every);
        assert_eq!(carried.chars().count(), 256);
        assert_eq!(bytes(&carried), Some(every));
        assert_eq!(bytes("ā"), None);
        assert_eq!(bytes(""), Some(Vec::new()));
    }

    #[test]
    fn each_status_of_the_platform_says_where_an_instance_stands() {
        let read = |word| status(word, None);
        assert_eq!(read("queued"), Some(Status::Running));
        assert_eq!(read("running"), Some(Status::Running));
        assert_eq!(read("waitingForPause"), Some(Status::Running));
        assert_eq!(read("waiting"), Some(Status::Waiting));
        assert_eq!(read("paused"), Some(Status::Paused));
        assert_eq!(read("complete"), Some(Status::Done));
        assert_eq!(read("terminated"), Some(Status::Ended));
        assert_eq!(read("unknown"), None);
        let failed = status("errored", Some(String::from("the card was refused")));
        assert_eq!(
            failed,
            Some(Status::Failed(Quoted::new("the card was refused")))
        );
        let quoted = status(
            "errored",
            Some(String::from("postgres://app:hunter2@db/app")),
        );
        let Some(Status::Failed(said)) = quoted else {
            panic!("it failed");
        };
        assert!(!said.as_str().contains("hunter2"), "{said}");
    }
}

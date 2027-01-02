use std::future::ready;
use std::sync::Arc;

use lunarlight_testkit::answered;
use serde_json::json;

use super::*;
use crate::api::{Api, Provider};
use crate::ask::{Ask, Message};
use crate::error::Kind;
use crate::testing::schema;

/// A host that runs the models of `provider`, each of which hands back
/// `answered`.
struct Host {
    provider: Provider,
    answered: &'static [u8],
}

impl Infer for Host {
    fn infer(
        &self,
        inference: &Inference,
    ) -> impl Future<Output = Result<Answer, InferError>> + Send {
        ready(if inference.provider() == self.provider {
            inference.read(self.answered)
        } else {
            Err(InferError::new(Kind::Unsupported))
        })
    }
}

const WORKERS: Host = Host {
    provider: Provider::WorkersAi,
    answered: br#"{"response":{"priority":"high"}}"#,
};

fn inference(api: &Api) -> Inference {
    api.infer(&Ask::new("m", schema(), 16).message(Message::user("The site is down.")))
        .unwrap()
}

/// What the model of `host` answers to `inference`, as code generic over
/// the port asks it.
fn asked(host: &impl Infer, inference: &Inference) -> Result<Answer, InferError> {
    answered(host.infer(inference)).unwrap()
}

#[test]
fn a_host_s_model_is_answered_through_the_port_and_held_to_the_schema() {
    let workers = inference(&Api::workers_ai());
    let answer = asked(&WORKERS, &workers).unwrap();
    assert_eq!(answer.value(), &json!({ "priority": "high" }));
    let off = Host {
        answered: br#"{"response":{"priority":"soon"}}"#,
        ..WORKERS
    };
    assert_eq!(asked(&off, &workers).unwrap_err().reason(), Kind::OffSchema);
    let spin = inference(&Api::spin());
    assert_eq!(
        asked(&WORKERS, &spin).unwrap_err().reason(),
        Kind::Unsupported
    );
}

#[test]
fn a_host_answers_as_itself_by_reference_in_a_box_an_arc_and_as_an_object() {
    let workers = inference(&Api::workers_ai());
    let alone = asked(&WORKERS, &workers).unwrap();
    let boxed: Box<dyn DynInfer> = Box::new(WORKERS);
    let shared: Arc<dyn DynInfer + Send> = Arc::new(WORKERS);
    let object: &dyn DynInfer = &WORKERS;
    assert_eq!(asked(&&WORKERS, &workers).unwrap(), alone);
    assert_eq!(asked(&boxed, &workers).unwrap(), alone);
    assert_eq!(asked(&shared, &workers).unwrap(), alone);
    assert_eq!(asked(&object, &workers).unwrap(), alone);
    assert_eq!(asked(&Arc::new(WORKERS), &workers).unwrap(), alone);
    let erased = answered(object.infer_boxed(&workers)).unwrap();
    assert_eq!(erased.unwrap(), alone);
}

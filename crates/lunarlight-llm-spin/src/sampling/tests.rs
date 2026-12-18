use lunarlight_llm::{Api, Ask, MOST_TEMPERATURE, Message, Schema};
use serde_json::json;

use super::*;

fn ask() -> Ask {
    let schema = Schema::new(json!({
        "type": "object",
        "properties": { "priority": { "type": "string", "enum": ["high", "low"] } },
        "required": ["priority"],
        "additionalProperties": false
    }))
    .unwrap();
    Ask::new("llama2-chat", schema, 48).message(Message::user("The site is down."))
}

#[test]
fn spin_s_own_sampling_is_the_default() {
    assert_eq!(Sampling::default(), Sampling::SPIN);
    assert_eq!(
        Sampling::SPIN,
        Sampling {
            repeat_penalty: 1.1,
            repeat_penalty_last_n: 64,
            temperature: 0.8,
            top_k: 40,
            top_p: 0.9,
        }
    );
}

#[test]
fn the_ask_s_most_tokens_and_temperature_hold_over_the_sampling_s() {
    let inference = Api::spin().infer(&ask()).unwrap();
    assert_eq!(Sampling::SPIN.of(&inference), (48, Sampling::SPIN));
    let warmer = Api::spin().infer(&ask().temperature(0.7)).unwrap();
    assert_eq!(
        Sampling::SPIN.of(&warmer),
        (
            48,
            Sampling {
                temperature: 0.7,
                ..Sampling::SPIN
            }
        )
    );
    let own = Sampling {
        repeat_penalty: 1.0,
        repeat_penalty_last_n: 0,
        temperature: 0.1,
        top_k: 1,
        top_p: 1.0,
    };
    assert_eq!(own.of(&inference), (48, own));
    assert_eq!(
        own.of(&warmer),
        (
            48,
            Sampling {
                temperature: 0.7,
                ..own
            }
        )
    );
}

#[test]
fn a_temperature_is_carried_as_the_nearest_f32() {
    for (asked, carried) in [
        (0.0, 0.0_f32),
        (0.7, 0.7),
        (1.0 / 3.0, 1.0 / 3.0),
        (MOST_TEMPERATURE, 2.0),
    ] {
        assert_eq!(narrowed(asked), Some(carried), "{asked}");
    }
}

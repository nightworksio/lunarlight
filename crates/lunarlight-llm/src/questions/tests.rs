use serde_json::json;

use super::*;

fn billing() -> Question {
    Question::noul("Is this message about billing?")
}

fn reason(questions: &Questions) -> Option<Kind> {
    questions.checked().err().map(|error| error.reason())
}

/// `inner` within `depth` objects, each holding the next by `x`.
fn objects(depth: usize, inner: Value) -> Value {
    (0..depth).fold(inner, |value, _| json!({ "x": value }))
}

#[test]
fn every_kind_is_named_as_typesafe_names_it() {
    let names: Vec<&str> = QuestionType::ALL.iter().map(|kind| kind.name()).collect();
    assert_eq!(names, ["noul", "choice", "score", "box"]);
    let made = [
        Question::noul("a"),
        Question::choice("a"),
        Question::score("a"),
        Question::locate("a"),
    ];
    let kinds: Vec<QuestionType> = made.iter().map(Question::kind).collect();
    assert_eq!(kinds, QuestionType::ALL);
    for kind in QuestionType::ALL {
        assert_eq!(QuestionType::named(kind.name()), Some(kind));
    }
    assert_eq!(QuestionType::named("Box"), None);
    assert_eq!(QuestionType::nearest("Box"), Some(QuestionType::Box));
}

#[test]
fn a_question_holds_what_it_was_given_in_its_order() {
    let noul = billing().yes("It is.").no(json!({ "means": "It is not." }));
    assert_eq!(
        noul.instructions(),
        &json!("Is this message about billing?")
    );
    assert_eq!(
        noul.options(),
        [
            ("true".to_owned(), json!("It is.")),
            ("false".to_owned(), json!({ "means": "It is not." }))
        ]
    );
    let score = Question::score("How urgent?").level("Later").level("Now");
    assert_eq!(score.levels(), [json!("Later"), json!("Now")]);
    assert_eq!(score.options(), []);
}

#[test]
fn questions_hold_what_they_were_given() {
    let image = Image::new(ImageType::Png, vec![1]);
    let questions = Questions::new("jev-1.14.0", json!({ "photo": "ref-1" }))
        .question("seen", Question::noul("Is there a cat?"))
        .image("ref-1", image.clone())
        .long_context();
    assert_eq!(questions.model(), "jev-1.14.0");
    assert_eq!(questions.state(), &json!({ "photo": "ref-1" }));
    assert_eq!(questions.questions().len(), 1);
    assert_eq!(questions.images(), [("ref-1".to_owned(), image)]);
    assert!(questions.long());
    assert!(questions.sees());
    assert!(questions.checked().is_ok());
    let plain = Questions::new("m", "s").question("a", billing());
    assert!(!plain.long());
    assert!(!plain.sees());
    assert!(
        Questions::new("m", "s")
            .question("where", Question::locate("Find it."))
            .sees()
    );
}

#[test]
fn questions_show_no_state_and_no_question_s_words() {
    let questions = Questions::new("m", "the secret-state")
        .question("a", Question::noul("the secret-question").yes("secret-yes"));
    let shown = format!("{questions:?}");
    for hidden in ["secret-state", "secret-question", "secret-yes"] {
        assert!(!shown.contains(hidden), "{shown}");
    }
    assert!(shown.contains("Noul"), "{shown}");
    let question = format!(
        "{:?}",
        Question::choice("secret-choice").option("a", "secret-a")
    );
    assert!(!question.contains("secret"), "{question}");
}

#[test]
fn a_question_shows_its_kind_and_how_much_it_holds() {
    let question = Question::score("Rate it.").level("low").level("high");
    // The instructions are shown as the length of their JSON, quotes and all.
    assert_eq!(
        format!("{question:?}"),
        "Question { kind: Score, instructions: 10, options: 0, levels: 2 }"
    );
    let question = Question::choice(json!(["a", "b"])).option("a", "x");
    assert_eq!(
        format!("{question:?}"),
        "Question { kind: Choice, instructions: 9, options: 1, levels: 0 }"
    );
}

#[test]
fn a_state_nests_no_deeper_than_typesafe_reads_in_objects_or_arrays() {
    let deepest = Questions::new("m", objects(MOST_STATE_DEPTH, json!(1))).question("a", billing());
    assert_eq!(reason(&deepest), None);
    let deeper =
        Questions::new("m", objects(MOST_STATE_DEPTH + 1, json!(1))).question("a", billing());
    assert_eq!(reason(&deeper), Some(Kind::BadQuestions));
    let mixed = Questions::new("m", objects(MOST_STATE_DEPTH, json!([]))).question("a", billing());
    assert_eq!(reason(&mixed), Some(Kind::BadQuestions));
    // A choice's options are an object that holds each meaning.
    let options = Questions::new("m", "s").question(
        "a",
        Question::choice("Which?").option("x", objects(MOST_STATE_DEPTH, json!(1))),
    );
    assert_eq!(reason(&options), Some(Kind::BadQuestions));
    let fits = Questions::new("m", "s").question(
        "a",
        Question::choice("Which?").option("x", objects(MOST_STATE_DEPTH - 1, json!(1))),
    );
    assert_eq!(reason(&fits), None);
}

#[test]
fn every_reference_together_is_held_to_typesafe_s_bound() {
    let references: Vec<String> = (0..MOST_REFERENCES / MOST_REFERENCE)
        .map(|place| format!("{place:04}{}", "r".repeat(MOST_REFERENCE - 4)))
        .collect();
    let named = |references: &[String]| {
        let text = references.join(" ");
        references.iter().fold(
            Questions::new("m", text).question("a", billing()),
            |questions, reference| {
                questions.image(reference.clone(), Image::new(ImageType::Jpeg, vec![1]))
            },
        )
    };
    assert_eq!(reason(&named(&references)), None);
    let mut more = references;
    more.push("one more".to_owned());
    assert_eq!(reason(&named(&more)), Some(Kind::BadQuestions));
}

#[test]
fn an_image_typesafe_does_not_read_is_refused_before_anything_else() {
    for kind in [ImageType::Gif, ImageType::Webp] {
        let questions = Questions::new("m", "ref").image("ref", Image::new(kind, vec![1]));
        assert_eq!(reason(&questions), Some(Kind::Unsupported), "{kind:?}");
    }
    let unnamed = Questions::new("", "s").question("a", billing());
    assert_eq!(reason(&unnamed), Some(Kind::BadModel));
}

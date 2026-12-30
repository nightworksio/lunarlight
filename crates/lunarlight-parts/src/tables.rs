//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the bounds and every name.

use lunarlight_testkit::every;
use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::heights::LEVELS;
use crate::notice::AGAIN;
use crate::{
    Activation, Area, Axis, ByHand, Direction, Edge, Focus, Key, Kind, MOST_DRAWN, MOST_HEIGHT,
    MOST_KEPT, MOST_NAME, MOST_PREFIX, MOST_ROWS, Role, State, Step, Uncopied, Unkept, Urgency,
    Way,
};

#[test]
fn the_tables_are_the_constants() {
    let kinds = every!(Kind: Empty, Twice, Many);
    let keys = every!(
        Key: Up,
        Down,
        Left,
        Right,
        Home,
        End,
        PageUp,
        PageDown,
        Enter,
        Space
    );
    let steps = every!(Step: Previous, Next, First, Last, PageBack, PageOn);
    let states = every!(State: Idle, Waiting, Checking, Checked, Failed);
    let roles = every!(Role: Listbox, Menu, List, Links);
    let ways = every!(Way: Link, Back, Close);
    let axes = every!(Axis: Vertical, Horizontal);
    let edges = every!(Edge: Start, End);
    let focuses = every!(Focus: Roving, Pointed);
    let directions = every!(Direction: Ltr, Rtl);
    let urgencies = every!(Urgency: Polite, Assertive);
    let activations = every!(Activation: Automatic, Manual);
    let by_hand = every!(ByHand: Field, Contents, Nothing);
    let uncopied = every!(Uncopied: Missing, Refused, Gesture, Unfocused, Failed);
    let areas = every!(Area: Local, Session);
    let unkept = every!(Unkept: Prefix, Name, Secret, Long, Missing, Full, Refused, Failed);
    assert_eq!(areas, Area::ALL);
    assert_eq!(unkept, Unkept::ALL);
    assert_eq!(by_hand, ByHand::ALL);
    assert_eq!(uncopied, Uncopied::ALL);
    assert_eq!(keys, Key::ALL);
    assert_eq!(steps, Step::ALL);
    assert_eq!(states, State::ALL);
    assert_eq!(roles, Role::ALL);
    assert_eq!(ways, Way::ALL);
    assert_eq!(axes, Axis::ALL);
    assert_eq!(edges, Edge::ALL);
    assert_eq!(focuses, Focus::ALL);
    assert_eq!(directions, Direction::ALL);
    assert_eq!(urgencies, Urgency::ALL);
    assert_eq!(activations, Activation::ALL);
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ACTIVATIONS": activations.map(Activation::name),
            "AGAIN": AGAIN.to_string(),
            "AREAS": areas.map(Area::name),
            "AXES": axes.map(Axis::name),
            "BY_HAND": by_hand.map(ByHand::name),
            "DIRECTIONS": directions.map(Direction::name),
            "EDGES": edges.map(Edge::name),
            "FOCUSES": focuses.map(Focus::name),
            "KEYS": keys.map(Key::name),
            "KINDS": kinds.map(|kind| (kind.name(), kind.to_string())),
            "LEVELS": LEVELS,
            "MOST_DRAWN": MOST_DRAWN,
            "MOST_HEIGHT": MOST_HEIGHT,
            "MOST_KEPT": MOST_KEPT,
            "MOST_NAME": MOST_NAME,
            "MOST_PREFIX": MOST_PREFIX,
            "MOST_ROWS": MOST_ROWS,
            "ROLES": roles.map(|role| (role.name(), role.list(), role.row())),
            "STATES": states.map(State::name),
            "STEPS": steps.map(Step::name),
            "UNCOPIED": uncopied.map(Uncopied::name),
            "UNKEPT": unkept.map(Unkept::name),
            "URGENCIES": urgencies.map(Urgency::name),
            "WAYS": ways.map(Way::name),
        }))
        .unwrap();
}

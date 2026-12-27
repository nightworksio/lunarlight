//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the bounds, every name, and
//! each list a stroke is told by.

use lunarlight_testkit::every;
use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::field::{CHOOSING, NO_TEXT};
use crate::kept::{CLOSING, FINDING, FUNCTIONS, MOVING};
use crate::platform::APPLE;
use crate::press::{COMPOSING, COMPOSING_CODE, HELD};
use crate::stroke::{BESIDE, PLACES, UNUSABLE};
use crate::written::{ORDER, WORDS};
use crate::{Input, Keeper, Kind, MOST_SHORTCUTS, MOST_STROKES, Modifier, Platform, Typing, Way};

#[test]
fn the_tables_are_the_constants() {
    let kinds = every!(
        Kind: Empty,
        Long,
        Modifier,
        Key,
        Shifted,
        Many,
        Scope,
        Twice,
        Clash,
        System,
        Assistive,
        Browser,
        Character
    );
    let modifiers = every!(Modifier: Primary, Control, Alt, Shift, Meta);
    let platforms = every!(Platform: Apple, Other);
    let keepers = every!(Keeper: System, Assistive, Browser);
    let typings = every!(Typing: Modified, Always, Never);
    let inputs = every!(Input: Text, Select);
    let ways = every!(Way: Setting, Focus);
    assert_eq!(modifiers, Modifier::ALL);
    assert_eq!(platforms, Platform::ALL);
    assert_eq!(keepers, Keeper::ALL);
    assert_eq!(typings, Typing::ALL);
    assert_eq!(inputs, Input::ALL);
    assert_eq!(ways, Way::ALL);
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "APPLE": APPLE,
            "BESIDE": BESIDE,
            "CHOOSING": CHOOSING,
            "CLOSING": CLOSING,
            "COMPOSING": COMPOSING,
            "COMPOSING_CODE": COMPOSING_CODE,
            "FINDING": FINDING,
            "FUNCTIONS": FUNCTIONS,
            "HELD": HELD,
            "INPUTS": inputs.map(Input::name),
            "KEEPERS": keepers.map(Keeper::name),
            "KINDS": kinds.map(|kind| (kind.name(), kind.to_string())),
            "MODIFIERS": modifiers.map(Modifier::name),
            "MOST_SHORTCUTS": MOST_SHORTCUTS,
            "MOST_STROKES": MOST_STROKES,
            "MOVING": MOVING,
            "NO_TEXT": NO_TEXT,
            "ORDER": ORDER.map(Modifier::name),
            "PLACES": PLACES,
            "PLATFORMS": platforms.map(Platform::name),
            "TYPINGS": typings.map(Typing::name),
            "UNUSABLE": UNUSABLE,
            "WAYS": ways.map(Way::name),
            "WORDS": WORDS.as_slice(),
        }))
        .unwrap();
}

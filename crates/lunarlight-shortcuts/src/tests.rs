//! What each rule answers at its edges, asked of the engine directly.

use super::*;

fn stroke(text: &str) -> Stroke {
    Stroke::read(text).unwrap()
}

fn keys(text: &str) -> Keys {
    Keys::read(text).unwrap()
}

/// The kind `text` is refused by as keys, or nothing where it is read.
fn refused(text: &str) -> Option<&'static str> {
    Keys::read(text).err().map(|error| error.kind())
}

type List = Shortcuts<&'static str, &'static str>;

/// A list on `platform`, over a page, a panel over it and a dialog alone.
fn list(
    platform: Platform,
    shortcuts: Vec<Shortcut<&'static str, &'static str>>,
) -> Result<List, Error> {
    let scopes = vec![
        Scope::over("page"),
        Scope::over("panel"),
        Scope::alone("dialog"),
    ];
    Shortcuts::new(platform, 1_000, scopes, shortcuts)
}

/// A shortcut of the page that does its own keys.
fn on_page(text: &'static str) -> Shortcut<&'static str, &'static str> {
    Shortcut::new(text, text, "page", keys(text))
}

/// A press of the letter `letter`.
fn letter(letter: &str) -> Press {
    Press::new(letter, &format!("Key{}", letter.to_uppercase()))
}

#[test]
fn a_stroke_is_read_and_written_the_same() {
    for text in [
        "s",
        "Shift+s",
        "Primary+Shift+s",
        "Primary+Control+Alt+Shift+Meta+Enter",
        "Control+Plus",
        "Alt+at:KeyB",
        "Shift+at:Slash",
        "?",
        "Shift+Space",
        "F13",
        "é",
    ] {
        assert_eq!(stroke(text).to_string(), text);
    }
    assert_eq!(stroke("S").to_string(), "s");
    // The key is the sign a press of it names, and `Plus` how it is written.
    assert_eq!(stroke("Control+Plus").key(), &Key::Written("+".to_owned()));
    // Two characters in lower case, and one key.
    assert_eq!(keys("Shift+İ").to_string(), "Shift+i");
    assert_eq!(keys("g i Enter").to_string(), "g i Enter");
    assert_eq!(keys("g i Enter").strokes().len(), 3);
}

#[test]
fn what_is_no_stroke_is_refused_by_its_kind() {
    for (text, kind) in [
        ("", "empty"),
        ("a  b", "key"),
        ("a b c d e", "long"),
        ("+", "modifier"),
        ("Ctrl+s", "modifier"),
        ("Shift+Shift+s", "modifier"),
        ("s+Shift", "modifier"),
        ("Shift+", "key"),
        ("Shift", "key"),
        ("Dead", "key"),
        ("enter", "key"),
        ("Page-Up", "key"),
        ("\u{7}", "key"),
        ("at:", "key"),
        ("at:K", "key"),
        ("at:keyK", "key"),
        ("at:ShiftLeft", "key"),
        ("Shift+?", "shifted"),
        ("Shift+1", "shifted"),
    ] {
        assert_eq!(refused(text), Some(kind), "{text}");
    }
    assert_eq!(refused("a b c d"), None);
    assert_eq!(Keys::new(Vec::new()).unwrap_err().reason(), Kind::Empty);
    let space = Stroke::new(&[], Key::Written(" ".to_owned()));
    assert_eq!(space.unwrap_err().reason(), Kind::Key);
}

#[test]
fn a_place_is_usually_what_the_united_states_keyboard_writes() {
    for (code, usual) in [
        ("KeyK", "k"),
        ("Digit7", "7"),
        ("Slash", "/"),
        ("NumpadEnter", "Enter"),
        ("Numpad7", "7"),
        ("NumpadAdd", "+"),
        ("IntlBackslash", "\\"),
        ("NumpadClear", "NumpadClear"),
        ("KeyKK", "KeyKK"),
        ("ArrowUp", "ArrowUp"),
    ] {
        assert_eq!(Key::Placed(code.to_owned()).usual(), usual);
    }
    assert_eq!(stroke("at:KeyK").key(), &Key::Placed("KeyK".to_owned()));
}

#[test]
fn a_platform_is_found_by_its_name_and_has_its_own_modifier() {
    for name in ["MacIntel", "macOS", "iPhone", "iPad", "iPod touch", "iOS"] {
        assert_eq!(Platform::of(name), Platform::Apple, "{name}");
    }
    for name in ["Win32", "Windows", "Linux x86_64", "Android", "", "a Mac"] {
        assert_eq!(Platform::of(name), Platform::Other, "{name}");
    }
    let primary = stroke("Primary+k");
    let held = |platform| primary.held(platform).into_iter().collect::<Vec<_>>();
    assert_eq!(held(Platform::Apple), [Modifier::Meta]);
    assert_eq!(held(Platform::Other), [Modifier::Control]);
}

#[test]
fn a_stroke_is_kept_by_whoever_gives_least() {
    let kept = |text: &str| Platform::ALL.map(|platform| keeper(&stroke(text), platform));
    let (system, reader, browser) = (
        Some(Keeper::System),
        Some(Keeper::Assistive),
        Some(Keeper::Browser),
    );
    for (text, apple, other) in [
        ("Tab", system, system),
        ("Shift+Tab", system, system),
        ("Primary+Space", system, system),
        ("Control+Escape", system, system),
        ("Escape", None, None),
        ("Shift+Escape", None, None),
        ("Space", browser, browser),
        ("Shift+Space", browser, browser),
        ("Meta+k", browser, system),
        ("Alt+F4", browser, system),
        ("Control+F4", browser, browser),
        ("F5", browser, browser),
        ("F13", None, None),
        ("Primary+w", system, system),
        ("Primary+Shift+n", system, system),
        ("Primary+q", system, system),
        ("Primary+t", system, system),
        ("Control+w", browser, system),
        ("Alt+w", browser, browser),
        ("w", None, None),
        ("Insert", reader, reader),
        ("Control+Alt+k", reader, browser),
        ("Control+k", browser, browser),
        ("Alt+k", browser, browser),
        ("Shift+k", None, None),
        ("Alt+ArrowLeft", browser, browser),
        ("ArrowLeft", browser, browser),
        ("Delete", None, None),
        ("Primary+Delete", None, None),
        ("/", browser, browser),
        ("'", browser, browser),
        ("at:Slash", browser, browser),
        ("at:NumpadDivide", browser, browser),
        ("Primary+at:Numpad0", browser, browser),
        ("at:Numpad0", None, None),
        ("?", None, None),
    ] {
        assert_eq!(kept(text), [apple, other], "{text}");
    }
}

#[test]
fn a_press_is_a_stroke_by_the_same_modifiers() {
    let (apple, other) = (Platform::Apple, Platform::Other);
    let k = letter("k");
    assert!(k.is(&stroke("k"), other));
    assert!(letter("K").is(&stroke("k"), other));
    assert!(!k.is(&stroke("Shift+k"), other));
    assert!(!k.is(&stroke("j"), other));
    let shifted = letter("K").holding(Modifier::Shift);
    assert!(shifted.is(&stroke("Shift+k"), other));
    assert!(!shifted.is(&stroke("k"), other));
    let command = letter("k").holding(Modifier::Meta);
    assert!(command.is(&stroke("Primary+k"), apple));
    assert!(!command.is(&stroke("Primary+k"), other));
    let control = letter("k").holding(Modifier::Control);
    assert!(control.is(&stroke("Primary+k"), other));
    assert!(!control.is(&stroke("Primary+k"), apple));
    assert!(Press::new(" ", "Space").is(&stroke("Space"), other));
    let dotted = Press::new("İ", "Quote").holding(Modifier::Shift);
    assert!(dotted.is(&stroke("Shift+i"), other));
}

#[test]
fn a_place_is_pressed_whatever_it_writes() {
    let other = Platform::Other;
    let far = Press::new("л", "KeyK");
    assert!(far.is(&stroke("at:KeyK"), other));
    assert!(!far.is(&stroke("k"), other));
    assert!(!Press::new("k", "KeyL").is(&stroke("at:KeyK"), other));
    assert!(
        !far.clone()
            .holding(Modifier::Alt)
            .is(&stroke("at:KeyK"), other)
    );
    assert!(far.holding(Modifier::Alt).is(&stroke("Alt+at:KeyK"), other));
    // `AltGr` writes a character, whether it is told of as two others or not.
    let euro = Press::new("€", "KeyE").alt_graph(true);
    assert!(!euro.is(&stroke("at:KeyE"), other));
    let both = euro.holding(Modifier::Control).holding(Modifier::Alt);
    assert!(!both.is(&stroke("Control+Alt+at:KeyE"), other));
    assert!(
        both.alt_graph(false)
            .is(&stroke("Control+Alt+at:KeyE"), other)
    );
    // Firefox says `AltGraph` of Option, which is a modifier of its own.
    let option = Press::new("å", "KeyA")
        .holding(Modifier::Alt)
        .alt_graph(true);
    assert!(option.is(&stroke("Alt+at:KeyA"), Platform::Apple));
}

#[test]
fn a_symbol_is_pressed_with_whatever_writes_it() {
    let (apple, other) = (Platform::Apple, Platform::Other);
    let question = Press::new("?", "Slash").holding(Modifier::Shift);
    assert!(question.is(&stroke("?"), other));
    assert!(Press::new("?", "KeyM").is(&stroke("?"), other));
    assert!(
        !question
            .clone()
            .holding(Modifier::Control)
            .is(&stroke("?"), other)
    );
    assert!(
        question
            .clone()
            .holding(Modifier::Control)
            .is(&stroke("Primary+?"), other)
    );
    assert!(!question.is(&stroke("Primary+?"), other));
    // Option writes `@` on some of Apple's keyboards, and `AltGr`, told of
    // as Control and Alt, on the others.
    let option = Press::new("@", "KeyL").holding(Modifier::Alt);
    assert!(option.is(&stroke("@"), apple));
    assert!(!option.is(&stroke("@"), other));
    assert!(option.is(&stroke("Alt+@"), apple));
    assert!(!Press::new("@", "KeyL").is(&stroke("Alt+@"), apple));
    let firefox = option.clone().alt_graph(true);
    assert!(firefox.is(&stroke("@"), apple));
    assert!(!firefox.holding(Modifier::Control).is(&stroke("@"), apple));
    let alt_graph = option.holding(Modifier::Control).alt_graph(true);
    assert!(alt_graph.is(&stroke("@"), other));
    assert!(!alt_graph.clone().alt_graph(false).is(&stroke("@"), other));
    assert!(!alt_graph.holding(Modifier::Meta).is(&stroke("@"), other));
    let letter = letter("k")
        .holding(Modifier::Control)
        .holding(Modifier::Alt)
        .alt_graph(true);
    assert!(!letter.is(&stroke("k"), other));
}

#[test]
fn a_list_is_refused_by_the_first_shortcut_that_may_not_be() {
    let error = |shortcuts| list(Platform::Other, shortcuts).unwrap_err();
    let told = |error: Error| (error.kind(), error.at(), error.with());
    let elsewhere = Shortcut::new("a", "a", "nowhere", keys("Delete"));
    assert_eq!(told(error(vec![elsewhere])), ("scope", Some(0), None));
    let twice = vec![on_page("Delete"), on_page("F13"), on_page("Delete")];
    assert_eq!(told(error(twice)), ("twice", Some(2), Some(0)));
    let kept = on_page("Primary+w").takes_over();
    assert_eq!(told(error(vec![kept])), ("system", Some(0), None));
    let read = on_page("Control+Alt+k").takes_over();
    assert_eq!(told(error(vec![read])), ("assistive", Some(0), None));
    let saved = on_page("Primary+s");
    assert_eq!(told(error(vec![saved])), ("browser", Some(0), None));
    let second = on_page("Delete").or(keys("F13 Tab"));
    assert_eq!(told(error(vec![second])), ("system", Some(0), None));

    let scopes = vec![Scope::over("page"), Scope::alone("page")];
    let page = Shortcuts::new(Platform::Other, 1, scopes, vec![on_page("Delete")]);
    assert_eq!(told(page.unwrap_err()), ("scope", None, None));
    let none = Shortcuts::new(Platform::Other, 1, Vec::new(), vec![on_page("Delete")]);
    assert_eq!(told(none.unwrap_err()), ("scope", Some(0), None));
}

#[test]
fn a_shortcut_of_characters_says_how_a_person_is_spared_it() {
    let kind = |shortcut| {
        let made = list(Platform::Other, vec![shortcut]);
        made.err().map(|error| error.kind())
    };
    for text in ["k", "Shift+k", "?", "at:KeyK", "g i"] {
        assert_eq!(kind(on_page(text)), Some("character"), "{text}");
        assert_eq!(kind(on_page(text).character(Way::Setting)), None, "{text}");
        assert_eq!(
            kind(on_page(text).character(Way::Focus)),
            Some("character"),
            "{text}"
        );
    }
    let space = on_page("Space").takes_over();
    assert_eq!(kind(space), Some("character"));
    let panel = Shortcut::new("k", "k", "panel", keys("k"));
    assert_eq!(kind(panel.clone()), Some("character"));
    assert_eq!(kind(panel.character(Way::Focus)), None);
    let either = on_page("Delete").or(keys("k"));
    assert_eq!(kind(either), Some("character"));
    assert_eq!(kind(on_page("Primary+k s").takes_over()), None);
    assert_eq!(kind(on_page("Escape")), None);
}

#[test]
fn keys_clash_where_one_is_the_other_or_its_start() {
    let clash = |ours: &str, theirs: &str| keys(ours).clashes(&keys(theirs));
    for (ours, theirs) in [
        ("k", "k"),
        ("g", "g i"),
        ("g i", "g"),
        ("k", "at:KeyK"),
        ("Primary+k", "Control+k"),
        ("Primary+k", "Meta+k"),
    ] {
        assert!(clash(ours, theirs), "{ours} and {theirs}");
    }
    for (ours, theirs) in [
        ("k", "j"),
        ("k", "Shift+k"),
        ("g i", "g h"),
        ("Control+k", "Meta+k"),
    ] {
        assert!(!clash(ours, theirs), "{ours} and {theirs}");
    }
}

#[test]
fn a_clash_names_both_and_is_one_of_a_scope() {
    let first = on_page("Delete");
    let third = Shortcut::new("third", "third", "page", keys("F14")).or(keys("Delete"));
    let error = list(
        Platform::Other,
        vec![first.clone(), on_page("F13"), third.clone()],
    )
    .unwrap_err();
    assert_eq!(
        (error.kind(), error.at(), error.with()),
        ("clash", Some(2), Some(0))
    );
    let panel = Shortcut {
        scope: "panel",
        ..third
    };
    assert!(list(Platform::Other, vec![first, panel]).is_ok());
}

#[test]
fn a_list_holds_a_thousand_and_no_more() {
    let many = |count: usize| {
        let shortcuts = (0..count)
            .map(|at| {
                let name = format!("F{}", at.saturating_add(13));
                Shortcut::new(at, "", "page", keys(&name))
            })
            .collect();
        Shortcuts::new(Platform::Other, 1, vec![Scope::over("page")], shortcuts)
    };
    assert_eq!(MOST_SHORTCUTS, 1_000);
    assert!(many(MOST_SHORTCUTS).is_ok());
    let error = many(MOST_SHORTCUTS + 1).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Many, None));
}

#[test]
fn a_sequence_is_waited_for_and_then_forgotten() {
    let shortcuts = vec![
        on_page("g i").character(Way::Setting),
        on_page("i").character(Way::Setting),
    ];
    let mut list = list(Platform::Other, shortcuts).unwrap();
    let (g, i) = (letter("g"), letter("i"));
    assert_eq!(list.press(&g, 5_000), Answer::Begun);
    assert_eq!(list.press(&i, 6_000), Answer::Act("g i"));
    assert_eq!(list.press(&i, 6_001), Answer::Act("i"));
    assert_eq!(list.press(&g, 7_000), Answer::Begun);
    assert_eq!(list.press(&i, 8_001), Answer::Act("i"));
    // Shift alone, as when the next stroke is to be a capital, ends
    // nothing, and neither does the first key held down.
    assert_eq!(list.press(&g, 9_000), Answer::Begun);
    assert_eq!(
        list.press(&Press::new("Shift", "ShiftLeft"), 9_001),
        Answer::Passed
    );
    assert_eq!(list.press(&g.clone().repeated(true), 9_002), Answer::Kept);
    assert_eq!(list.press(&i, 9_003), Answer::Act("g i"));
    // What does not go on with it ends it, and is a press of its own.
    assert_eq!(list.press(&g, 9_100), Answer::Begun);
    assert_eq!(list.press(&letter("x"), 9_101), Answer::Passed);
    assert_eq!(list.press(&i, 9_102), Answer::Act("i"));
    assert_eq!(list.press(&g, 9_200), Answer::Begun);
    assert_eq!(list.press(&g, 9_201), Answer::Begun);
    assert_eq!(list.press(&i, 9_202), Answer::Act("g i"));
}

#[test]
fn a_key_held_down_acts_again_only_where_it_is_said_to() {
    let shortcuts = vec![on_page("F13"), on_page("F14").repeats(), on_page("F15 F16")];
    let mut list = list(Platform::Other, shortcuts).unwrap();
    let held = |key: &str| Press::new(key, key).repeated(true);
    assert_eq!(list.press(&Press::new("F13", "F13"), 0), Answer::Act("F13"));
    assert_eq!(list.press(&held("F13"), 1), Answer::Kept);
    assert_eq!(list.press(&held("F14"), 2), Answer::Act("F14"));
    assert_eq!(list.press(&held("F15"), 3), Answer::Kept);
    assert_eq!(list.press(&Press::new("F16", "F16"), 4), Answer::Passed);
}

#[test]
fn nothing_acts_while_an_input_method_composes() {
    let shortcuts = vec![
        on_page("Escape").typing(Typing::Always),
        on_page("F13 F14"),
        on_page("F14"),
        on_page("Alt+at:KeyB").takes_over(),
    ];
    let mut list = list(Platform::Other, shortcuts).unwrap();
    let escape = Press::new("Escape", "Escape").typing(Some(Input::Text));
    assert_eq!(list.press(&escape, 0), Answer::Act("Escape"));
    let composing = escape.clone().composing(true, 27);
    assert_eq!(list.press(&composing, 1), Answer::Passed);
    let told_by_code = escape.clone().composing(false, 229);
    assert_eq!(list.press(&told_by_code, 2), Answer::Passed);
    let neither = escape.composing(false, 27);
    assert_eq!(list.press(&neither, 3), Answer::Act("Escape"));
    // A composition ends a sequence.
    assert_eq!(list.press(&Press::new("F13", "F13"), 4), Answer::Begun);
    assert_eq!(list.press(&composing, 5), Answer::Passed);
    assert_eq!(list.press(&Press::new("F14", "F14"), 6), Answer::Act("F14"));
    // Nor does a key known by its place, which a composition does not change.
    let placed = letter("b").holding(Modifier::Alt);
    assert_eq!(list.press(&placed, 7), Answer::Act("Alt+at:KeyB"));
    let composing = placed.composing(true, 66);
    assert_eq!(list.press(&composing, 8), Answer::Passed);
}

#[test]
fn a_text_that_is_typed_is_left_alone() {
    let shortcuts = || {
        vec![
            on_page("k").character(Way::Setting),
            on_page("Primary+k s").takes_over(),
            on_page("Alt+at:KeyB").takes_over(),
            on_page("Primary+z").takes_over().typing(Typing::Never),
            on_page("Escape").typing(Typing::Always),
            on_page("F13"),
        ]
    };
    let mut other = list(Platform::Other, shortcuts()).unwrap();
    let field = |press: Press| press.typing(Some(Input::Text));
    let control = |name: &str| field(letter(name).holding(Modifier::Control));
    assert_eq!(other.press(&letter("k"), 0), Answer::Act("k"));
    assert_eq!(other.press(&field(letter("k")), 1), Answer::Passed);
    assert_eq!(other.press(&control("k"), 2), Answer::Begun);
    assert_eq!(
        other.press(&field(letter("s")), 3),
        Answer::Act("Primary+k s")
    );
    assert_eq!(other.press(&control("z"), 4), Answer::Passed);
    assert_eq!(
        other.press(&letter("z").holding(Modifier::Control), 5),
        Answer::Act("Primary+z")
    );
    let escape = field(Press::new("Escape", "Escape"));
    assert_eq!(other.press(&escape, 6), Answer::Act("Escape"));
    assert_eq!(
        other.press(&field(Press::new("F13", "F13")), 7),
        Answer::Passed
    );
    // Alt with a letter is a command on one keyboard, and on Apple's a
    // character.
    let alt = field(Press::new("b", "KeyB").holding(Modifier::Alt));
    assert_eq!(other.press(&alt, 8), Answer::Act("Alt+at:KeyB"));
    let mut apple = list(Platform::Apple, shortcuts()).unwrap();
    assert_eq!(apple.press(&alt, 0), Answer::Passed);
    assert_eq!(
        apple.press(&alt.typing(None), 1),
        Answer::Act("Alt+at:KeyB")
    );
    // With a key that writes nothing Option is a modifier as Alt is.
    let shortcuts = ["Alt+ArrowDown", "Alt+Enter", "Alt+at:Digit7", "Alt+F13"];
    let shortcuts = shortcuts.map(|keys| on_page(keys).takes_over());
    let mut apple = list(Platform::Apple, shortcuts.into()).unwrap();
    let mut option = |key: &str, code: &str| {
        let press = Press::new(key, code).holding(Modifier::Alt);
        apple.press(&field(press), 0)
    };
    let down = option("ArrowDown", "ArrowDown");
    assert_eq!(down, Answer::Act("Alt+ArrowDown"));
    assert_eq!(option("F13", "F13"), Answer::Act("Alt+F13"));
    assert_eq!(option("Enter", "Enter"), Answer::Passed);
    assert_eq!(option("¶", "Digit7"), Answer::Passed);
    // Shift with a letter writes one everywhere.
    let shifted = vec![on_page("Shift+j").character(Way::Setting)];
    let mut capital = list(Platform::Other, shifted).unwrap();
    let press = Press::new("J", "KeyJ").holding(Modifier::Shift);
    assert_eq!(capital.press(&field(press.clone()), 0), Answer::Passed);
    assert_eq!(capital.press(&press, 1), Answer::Act("Shift+j"));
}

#[test]
fn a_select_keeps_the_keys_it_is_gone_through_by() {
    let shortcuts = vec![
        on_page("Alt+ArrowDown").takes_over(),
        on_page("Alt+PageUp").takes_over().typing(Typing::Always),
        on_page("Primary+Enter").takes_over(),
        on_page("Alt+Home").takes_over().typing(Typing::Never),
        on_page("k").character(Way::Setting),
    ];
    let mut list = list(Platform::Other, shortcuts).unwrap();
    let alt = |name: &str| Press::new(name, name).holding(Modifier::Alt);
    let select = |press: Press| press.typing(Some(Input::Select));
    let text = |press: Press| press.typing(Some(Input::Text));
    let down = || alt("ArrowDown");
    assert_eq!(list.press(&down(), 0), Answer::Act("Alt+ArrowDown"));
    assert_eq!(list.press(&text(down()), 1), Answer::Act("Alt+ArrowDown"));
    assert_eq!(list.press(&select(down()), 2), Answer::Passed);
    // One that says it always holds takes them.
    let page = select(alt("PageUp"));
    assert_eq!(list.press(&page, 3), Answer::Act("Alt+PageUp"));
    assert_eq!(list.press(&select(alt("Home")), 4), Answer::Passed);
    assert_eq!(list.press(&alt("Home"), 5), Answer::Act("Alt+Home"));
    // What it has no use for is a shortcut's as in a text.
    let enter = Press::new("Enter", "Enter").holding(Modifier::Control);
    assert_eq!(list.press(&select(enter), 6), Answer::Act("Primary+Enter"));
    assert_eq!(list.press(&select(letter("k")), 7), Answer::Passed);
}

#[test]
fn what_is_declined_is_the_browser_s_while_the_key_is_down() {
    let shortcuts = vec![on_page("F13"), on_page("F14").repeats(), on_page("F15 F16")];
    let mut list = list(Platform::Other, shortcuts).unwrap();
    let press = |key: &str| Press::new(key, key);
    let held = |key: &str| press(key).repeated(true);
    assert_eq!(list.press(&press("F13"), 0), Answer::Act("F13"));
    list.decline();
    assert_eq!(list.press(&held("F13"), 1), Answer::Passed);
    assert_eq!(list.press(&held("F13"), 2), Answer::Passed);
    // A key that was down before the list was there was not declined.
    let mut fresh = super::tests::list(Platform::Other, vec![on_page("F13")]).unwrap();
    assert_eq!(fresh.press(&held("F13"), 0), Answer::Kept);
    // Pressed anew it is asked about anew.
    assert_eq!(list.press(&press("F13"), 3), Answer::Act("F13"));
    assert_eq!(list.press(&held("F13"), 4), Answer::Kept);
    // One that repeats is asked about each time.
    assert_eq!(list.press(&press("F14"), 5), Answer::Act("F14"));
    list.decline();
    assert_eq!(list.press(&held("F14"), 6), Answer::Act("F14"));
    assert_eq!(list.press(&press("F15"), 7), Answer::Begun);
    assert_eq!(list.press(&held("F15"), 8), Answer::Kept);
}

#[test]
fn a_scope_covers_those_below_it() {
    let page = on_page("F13");
    let below = on_page("F14");
    let panel = Shortcut::new("panel", "panel", "panel", keys("F13 F15"));
    let dialog = Shortcut::new("dialog", "dialog", "dialog", keys("F16"));
    let mut list = list(Platform::Other, vec![page, below, panel, dialog]).unwrap();
    let press = |key: &str| Press::new(key, key);
    assert_eq!(list.press(&press("F13"), 0), Answer::Act("F13"));
    assert_eq!(list.press(&press("F16"), 1), Answer::Passed);

    assert!(list.open(&"panel"));
    assert!(!list.open(&"nowhere"));
    assert_eq!(list.press(&press("F13"), 2), Answer::Begun);
    assert_eq!(list.press(&press("F15"), 3), Answer::Act("panel"));
    assert_eq!(list.press(&press("F14"), 4), Answer::Act("F14"));

    assert!(list.open(&"dialog"));
    assert_eq!(list.press(&press("F16"), 5), Answer::Act("dialog"));
    assert_eq!(list.press(&press("F14"), 6), Answer::Passed);
    // A panel opened over the dialog holds, and what is below the dialog
    // still does not.
    assert!(list.close(&"panel"));
    assert!(list.open(&"panel"));
    assert_eq!(list.press(&press("F13"), 7), Answer::Begun);
    // Closing the scope forgets what was begun in it.
    assert!(list.close(&"panel"));
    assert!(!list.close(&"panel"));
    assert_eq!(list.press(&press("F15"), 8), Answer::Passed);
    assert_eq!(list.press(&press("F14"), 9), Answer::Passed);
    assert!(list.close(&"dialog"));
    assert_eq!(list.press(&press("F14"), 10), Answer::Act("F14"));
    assert!(!list.close(&"page"));
    assert!(!list.close(&"nowhere"));
}

#[test]
fn a_scope_is_open_until_the_last_that_holds_it_lets_go() {
    let panel = Shortcut::new("panel", "panel", "panel", keys("F14 F15"));
    let mut list = list(Platform::Other, vec![on_page("F13"), panel]).unwrap();
    let press = |key: &str| Press::new(key, key);
    assert!(list.open(&"panel"));
    assert_eq!(list.press(&press("F14"), 0), Answer::Begun);
    // One more that holds it changes nothing, and ends no sequence. Neither
    // does the first of them that lets go.
    assert!(!list.open(&"panel"));
    assert_eq!(list.press(&press("F15"), 1), Answer::Act("panel"));
    assert_eq!(list.press(&press("F14"), 2), Answer::Begun);
    assert!(!list.close(&"panel"));
    assert_eq!(list.press(&press("F15"), 3), Answer::Act("panel"));
    assert!(list.close(&"panel"));
    assert_eq!(list.press(&press("F14"), 4), Answer::Passed);
    assert!(!list.close(&"panel"));
    // Nobody who lets go of nothing is counted.
    assert!(list.open(&"panel"));
    assert_eq!(list.press(&press("F14"), 5), Answer::Begun);
}

#[test]
fn a_scope_that_is_held_in_a_dialog_too_is_left_below_it() {
    let panel = Shortcut::new("panel", "panel", "panel", keys("F14"));
    let mut list = list(Platform::Other, vec![on_page("F13"), panel]).unwrap();
    let does = |list: &mut Shortcuts<&'static str, &'static str>, key: &str| {
        list.press(&Press::new(key, key), 0)
    };
    assert!(list.open(&"panel") && list.open(&"dialog"));
    assert_eq!(does(&mut list, "F14"), Answer::Passed);
    assert!(list.open(&"panel"));
    assert_eq!(does(&mut list, "F14"), Answer::Act("panel"));
    assert_eq!(does(&mut list, "F13"), Answer::Passed);
    // The page is what opens no scope over a dialog.
    assert!(!list.open(&"page"));
    assert_eq!(does(&mut list, "F13"), Answer::Passed);
    assert!(list.close(&"panel"));
    assert_eq!(does(&mut list, "F14"), Answer::Passed);
    assert!(list.close(&"dialog"));
    assert_eq!(does(&mut list, "F14"), Answer::Act("panel"));
    assert!(list.close(&"panel"));
    assert_eq!(does(&mut list, "F14"), Answer::Passed);
}

#[test]
fn opening_and_turning_forget_what_was_begun() {
    let mut list = list(Platform::Other, vec![on_page("F13 F14"), on_page("F15")]).unwrap();
    let press = |key: &str| Press::new(key, key);
    assert_eq!(list.press(&press("F13"), 0), Answer::Begun);
    assert!(list.open(&"panel"));
    assert_eq!(list.press(&press("F14"), 1), Answer::Passed);
    assert_eq!(list.press(&press("F13"), 2), Answer::Begun);
    assert!(list.turn(&"F15", true));
    assert_eq!(list.press(&press("F14"), 3), Answer::Passed);
    assert_eq!(list.press(&press("F13"), 4), Answer::Begun);
    assert_eq!(list.remap(&"F15", vec![keys("F16")]), Ok(true));
    assert_eq!(list.press(&press("F14"), 5), Answer::Passed);
    assert_eq!(list.press(&press("F13"), 6), Answer::Begun);
    assert!(list.close(&"panel"));
    assert_eq!(list.press(&press("F14"), 7), Answer::Passed);
}

#[test]
fn a_person_turns_a_shortcut_off_and_gives_it_other_keys() {
    let shortcuts = vec![
        on_page("k").character(Way::Setting),
        on_page("Delete"),
        on_page("Escape"),
    ];
    let mut list = list(Platform::Other, shortcuts).unwrap();
    assert!(list.turn(&"k", false));
    assert_eq!(list.press(&letter("k"), 0), Answer::Passed);
    assert!(!list.help(Platform::Other, &english)[0].on);
    assert!(list.turn(&"k", true));
    assert!(!list.turn(&"nothing", true));

    let control = letter("j").holding(Modifier::Control);
    assert_eq!(list.remap(&"k", vec![keys("Primary+j")]), Ok(true));
    assert_eq!(list.press(&control, 1), Answer::Act("k"));
    assert_eq!(list.press(&letter("k"), 2), Answer::Passed);
    assert_eq!(list.keys(&"k"), Some([keys("Primary+j")].as_slice()));
    assert_eq!(list.keys(&"nothing"), None);
    assert_eq!(list.remap(&"nothing", vec![keys("j")]), Ok(false));

    let told = |answer: Result<bool, Error>| {
        let error = answer.unwrap_err();
        (error.kind(), error.at(), error.with())
    };
    assert_eq!(told(list.remap(&"k", Vec::new())), ("empty", Some(0), None));
    let clash = list.remap(&"k", vec![keys("Delete")]);
    assert_eq!(told(clash), ("clash", Some(0), Some(1)));
    let character = list.remap(&"Delete", vec![keys("d")]);
    assert_eq!(told(character), ("character", Some(1), None));
    let kept = list.remap(&"k", vec![keys("Tab")]);
    assert_eq!(told(kept), ("system", Some(0), None));
    assert_eq!(list.press(&control, 3), Answer::Act("k"));

    // Its own keys back, unless another has them by then.
    assert_eq!(list.remap(&"Escape", vec![keys("Primary+k")]), Ok(true));
    assert_eq!(list.restore(&"k"), Ok(true));
    assert_eq!(list.press(&letter("k"), 4), Answer::Act("k"));
    assert_eq!(list.remap(&"Delete", vec![keys("Escape")]), Ok(true));
    let taken = list.restore(&"Escape");
    assert_eq!(told(taken), ("clash", Some(2), Some(1)));
    assert_eq!(list.restore(&"nothing"), Ok(false));
}

#[test]
fn keys_are_written_as_each_platform_writes_them() {
    let on = |text: &str, platform| {
        let written = written(&keys(text), platform, &english);
        (written.shown, written.spoken, written.aria)
    };
    for (text, platform, shown, spoken, aria) in [
        (
            "Primary+Shift+k",
            Platform::Apple,
            "⇧⌘K",
            "Shift Command K",
            Some("Shift+Meta+K"),
        ),
        (
            "Primary+Shift+k",
            Platform::Other,
            "Ctrl+Shift+K",
            "Control Shift K",
            Some("Control+Shift+K"),
        ),
        (
            "Control+Alt+ArrowUp",
            Platform::Apple,
            "⌃⌥↑",
            "Control Option Up Arrow",
            Some("Control+Alt+ArrowUp"),
        ),
        (
            "Alt+at:KeyB",
            Platform::Other,
            "Alt+B",
            "Alt B",
            Some("Alt+B"),
        ),
        ("g i", Platform::Other, "G I", "G then I", None),
        ("?", Platform::Other, "?", "Question Mark", None),
        (
            "Primary+7",
            Platform::Other,
            "Ctrl+7",
            "Control 7",
            Some("Control+7"),
        ),
        (
            "Primary+,",
            Platform::Apple,
            "⌘,",
            "Command Comma",
            Some("Meta+,"),
        ),
        ("Delete", Platform::Other, "Del", "Delete", Some("Delete")),
        (
            "Control+at:NumpadAdd",
            Platform::Other,
            "Ctrl++",
            "Control Plus",
            Some("Control+Plus"),
        ),
        (
            "Primary+*",
            Platform::Other,
            "Ctrl+*",
            "Control Asterisk",
            None,
        ),
        ("F13", Platform::Apple, "F13", "F13", Some("F13")),
        (
            "Shift+ß",
            Platform::Other,
            "Shift+ß",
            "Shift ß",
            Some("Shift+ß"),
        ),
    ] {
        let expected = (shown.to_owned(), spoken.to_owned(), aria.map(str::to_owned));
        assert_eq!(on(text, platform), expected, "{text}");
    }
}

#[test]
fn the_help_is_the_whole_list_in_the_words_it_is_handed() {
    let shortcuts = vec![
        on_page("Delete").or(keys("F13 F14")),
        Shortcut::new("away", "Sluiten", "dialog", keys("Escape")),
    ];
    let list = list(Platform::Other, shortcuts).unwrap();
    let words = |name: &str| format!("<{name}>");
    let help = list.help(Platform::Other, &words);
    assert_eq!(help.len(), 2);
    assert_eq!(help[0].keys.len(), 2);
    assert_eq!(help[0].keys[1].spoken, "<F13> <then> <F14>");
    let away = &help[1];
    assert_eq!((away.does, away.label.as_str()), ("away", "Sluiten"));
    assert_eq!((away.scope, away.on), ("dialog", true));
    assert_eq!(away.keys[0].spoken, "<Escape>");
}

#[test]
fn an_element_takes_what_is_typed_by_what_it_is() {
    for (tag, kind, editable, takes) in [
        ("input", "text", false, Some(Input::Text)),
        ("INPUT", "search", false, Some(Input::Text)),
        ("input", "a-new-one", false, Some(Input::Text)),
        ("input", "checkbox", false, None),
        ("input", "SUBMIT", false, None),
        ("textarea", "", false, Some(Input::Text)),
        ("SELECT", "", false, Some(Input::Select)),
        // Within a text that is edited it is a `<select>` all the same.
        ("select", "", true, Some(Input::Select)),
        ("button", "", false, None),
        ("div", "text", false, None),
        ("div", "", true, Some(Input::Text)),
    ] {
        assert_eq!(Input::of(tag, kind, editable), takes, "{tag} {kind}");
    }
}

//! A page that is tried by the keyboard: each part of `lunarlight-parts` and
//! the shortcuts, over the elements of `page.html`. CI tries it in a browser
//! (`.github/scripts/page.sh`), and a person with a screen reader, as
//! `.docs/guides/try-a-page.md` says.
//!
//! It is written over the DOM alone, as an application with no framework
//! would be, and its listeners last as long as the page.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub(crate) mod shown {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use js_sys::{JSON, Math, Reflect};
    use lunarlight_dom::{
        Listener, NotCopied, Timer, Waited, ask_before_closing, closed, copy, direction, dress,
        height, listen, mark_of, mark_value, moment, open, platform, pressed, say, scroll, settle,
        view,
    };
    use lunarlight_parts::{
        Activation, Asking, Axis, Changed, Dialog, Edge, Field, Key, Leave, Leaving, List, Mark,
        Move, Name, Notices, Plan, Role, State, Step, Tabs, Urgency, Walked, Way, id,
    };
    use lunarlight_shortcuts::{
        Answer, Error, Keys, Platform, Scope, Shortcut, Shortcuts, Way as Spared, english,
    };
    use wasm_bindgen::prelude::*;
    use web_sys::{
        Document, Element, Event, EventTarget, HtmlElement, KeyboardEvent, Storage, Window,
    };

    /// How many rows the list has.
    const ROWS: usize = 5_000;
    /// How long a person pauses before their name is checked.
    const PAUSE_MS: u64 = 500;
    /// How long the content that comes late takes, which is made up here.
    const LATE_MS: u64 = 2_000;
    /// How long the check, which is made up here, takes.
    const CHECK_MS: u64 = 1_500;

    type Done = Result<(), JsValue>;

    /// The page: its window, its document, what is read aloud on it, its
    /// shortcuts, and whether those of single letters are on.
    struct Page {
        window: Window,
        document: Document,
        notices: RefCell<Notices>,
        shortcuts: RefCell<Shortcuts<Does, &'static str>>,
        letters: Cell<bool>,
    }

    impl Page {
        fn element(&self, id: &str) -> Result<Element, JsValue> {
            let found = self.document.get_element_by_id(id);
            found.ok_or_else(|| format!("the page has no element {id}").into())
        }

        fn say(&self, text: &str) -> Done {
            let region = self.element("notices")?;
            say(&region, &mut self.notices.borrow_mut(), text);
            Ok(())
        }

        /// Gives the focus to the element `id`, or to the page's title.
        fn focus(&self, id: &str) -> Done {
            if settle(&self.document, &Plan::new("title").or(id)).is_none() {
                self.say("The focus was lost")?;
            }
            Ok(())
        }

        /// Opens `dialog` in the element `id`. Its scope holds alone, so that
        /// no shortcut acts on the page behind it, and Escape is its own.
        fn open(&self, id: &str, dialog: &Dialog) -> Done {
            let element = self.element(id)?;
            open(&self.document, element.unchecked_ref(), dialog)?;
            self.shortcuts.borrow_mut().open(&"dialog");
            Ok(())
        }

        /// The value of the button the dialog `id` was closed by, which is
        /// empty where it was closed by Escape.
        fn answer(&self, id: &str) -> Result<String, JsValue> {
            self.shortcuts.borrow_mut().close(&"dialog");
            let element = self.element(id)?;
            let answer = Reflect::get(&element, &"returnValue".into())?;
            // It stays from one time to the next otherwise.
            Reflect::set(&element, &"returnValue".into(), &"".into())?;
            Ok(answer.as_string().unwrap_or_default())
        }

        fn write(&self, id: &str, text: &str) -> Done {
            self.element(id)?.set_text_content(Some(text));
            Ok(())
        }

        /// Calls `heard` for each `event` of the element `id`, for as long as
        /// the page is there.
        fn on(
            self: &Rc<Self>,
            id: &str,
            event: &'static str,
            heard: impl Fn(&Page, &Event) -> Done + 'static,
        ) -> Done {
            let page = Rc::clone(self);
            let element = self.element(id)?;
            keep(Listener::new(&element, event, move |event| {
                // What a listener throws is in the browser's console.
                if let Err(thrown) = heard(&page, &event) {
                    wasm_bindgen::throw_val(thrown);
                }
            })?);
            Ok(())
        }
    }

    /// Keeps `value` for as long as the page is there.
    fn keep<T: 'static>(value: T) {
        Box::leak(Box::new(value));
    }

    /// The id of the element `event` was sent to.
    fn target(event: &Event) -> String {
        let at: Option<Element> = event.target().map(JsCast::unchecked_into);
        at.map(|at| at.id()).unwrap_or_default()
    }

    /// What a person typed in `element`.
    fn typed(element: &Element) -> String {
        Reflect::get(element, &"value".into())
            .ok()
            .and_then(|value| value.as_string())
            .unwrap_or_default()
    }

    /// What the browser keeps for as long as the tab is there.
    fn kept(page: &Page) -> Result<Storage, JsValue> {
        let storage = page.window.session_storage()?;
        storage.ok_or_else(|| "the browser keeps nothing".into())
    }

    /// The name of this entry of the browser's history, given where it has
    /// none. The entry has it for its state, so that a list that was gone to
    /// twice has two places, and a page that is loaded again finds its own.
    fn entry(page: &Page) -> Result<String, JsValue> {
        let history = page.window.history()?;
        if let Some(name) = history.state()?.as_string() {
            return Ok(name);
        }
        let name = format!("rows {}", Math::random());
        history.replace_state(&name.as_str().into(), "")?;
        Ok(name)
    }

    /// Where the person was in the list the last time the page was at
    /// `entry`, where it was.
    fn left(page: &Page, entry: &str) -> Result<Option<Mark>, JsValue> {
        let text = kept(page)?.get_item(entry)?;
        let value = text.and_then(|text| JSON::parse(&text).ok());
        Ok(value.as_ref().and_then(mark_of))
    }

    /// The list of rows, and what it is filtered from and by.
    struct Rows {
        list: List,
        all: Vec<String>,
        filter: String,
    }

    impl Rows {
        /// The elements that are drawn, in their order.
        fn drawn(page: &Page) -> Result<Vec<HtmlElement>, JsValue> {
            let drawn = page.document.query_selector_all("#rows > div")?;
            let rows = (0..drawn.length()).filter_map(|at| drawn.item(at));
            Ok(rows.map(JsCast::unchecked_into).collect())
        }

        /// Draws the rows near the view, and the one Tab reaches. An element
        /// that is there already stays, so that the one with the focus keeps
        /// it.
        fn draw(&self, page: &Page) -> Done {
            let scroller = page.element("scroller")?;
            let rows = page.element("rows")?;
            dress(&rows, &self.list.attributes())?;
            rows.set_attribute("style", &format!("height: {}px", self.list.height()))?;
            let drawn = self.list.draw(&view(&scroller, 200));
            let mut places: Vec<usize> = (drawn.first..drawn.end).chain(drawn.kept).collect();
            places.sort_unstable();
            let keys = places.iter().filter_map(|at| self.list.keys().get(*at));
            let keys: Vec<(&String, String)> = keys.map(|key| (key, id("rows", key))).collect();
            for row in Self::drawn(page)? {
                if !keys.iter().any(|(_, id)| *id == row.id()) {
                    row.remove();
                }
            }
            // From the last to the first, each before the one after it, so that
            // the page has them in the order of the list.
            let mut after: Option<Element> = None;
            for (key, id) in keys.iter().rev() {
                let row = if let Some(row) = page.document.get_element_by_id(id) {
                    row
                } else {
                    let row = page.document.create_element("div")?;
                    row.set_text_content(Some(&format!("Message {key}")));
                    rows.insert_before(&row, after.as_deref())?;
                    row
                };
                dress(&row, &self.list.row(key).unwrap_or_default())?;
                let top = self.list.top(key).unwrap_or_default();
                // Some messages are longer than others.
                let more = key.parse::<usize>().unwrap_or_default() % 3;
                let style = format!("top: {top}px; padding-bottom: {more}rem");
                row.set_attribute("style", &style)?;
                after = Some(row);
            }
            Ok(())
        }

        /// Draws the rows with the list scrolled to `top`. It is as high as
        /// its rows are first, or the browser would not scroll it so far.
        fn draw_at(&self, page: &Page, top: u64) -> Done {
            self.draw(page)?;
            scroll(&page.element("scroller")?, top);
            self.draw(page)
        }

        /// Goes where `moved` says, with the row in view. The rows it comes
        /// to are as high as was guessed until they are drawn, so it is
        /// brought into view again once they are measured.
        fn go(&mut self, page: &Page, moved: Option<Move>) -> Done {
            let Some(moved) = moved else {
                return Ok(());
            };
            let scroller = page.element("scroller")?;
            for _ in 0..2 {
                if let Some(top) = self.list.reveal(&view(&scroller, 0)) {
                    scroll(&scroller, top);
                }
                self.draw(page)?;
                self.measure(page)?;
            }
            page.focus(&moved.id)
        }

        /// Keeps where the person is in the list for when they come back.
        fn keep(&self, page: &Page, entry: &str) -> Done {
            let mark = self.list.mark(&view(&page.element("scroller")?, 0));
            let text = JSON::stringify(&mark_value(&mark)?)?;
            kept(page)?.set_item(entry, &String::from(text))
        }

        /// Gives the list the rows that the filter leaves, and answers what
        /// became of the active one.
        fn show(&mut self, page: &Page) -> Result<Changed, JsValue> {
            let scroller = page.element("scroller")?;
            let keys = self.all.iter().filter(|key| key.contains(&self.filter));
            let changed = self
                .list
                .change(keys.cloned().collect(), view(&scroller, 0).top)
                .map_err(|error| JsValue::from(error.to_string()))?;
            self.draw_at(page, changed.top)?;
            Ok(changed)
        }

        /// Takes out the active row, whose neighbour gets the focus.
        fn remove(&mut self, page: &Page) -> Done {
            let Some(gone) = self.list.active().map(str::to_owned) else {
                return page.say("No message is chosen");
            };
            self.all.retain(|key| *key != gone);
            let changed = self.show(page)?;
            self.go(page, changed.moved)?;
            if changed.emptied {
                page.focus("title")?;
            }
            page.say(&format!("Message {gone} deleted"))
        }

        /// Holds the rows to those with `filter` in them. The focus is in
        /// the field that is typed in, and stays there.
        fn hold(&mut self, page: &Page, filter: String) -> Done {
            self.filter = filter;
            self.show(page)?;
            page.say(&format!("{} messages", self.list.keys().len()))
        }

        /// Measures the rows that are drawn, which a larger text changes.
        /// What is seen moves by as much as the rows above it were found to
        /// differ, so the list is scrolled by that.
        fn measure(&mut self, page: &Page) -> Done {
            let scroller = page.element("scroller")?;
            let seen = view(&scroller, 0);
            let first = self.list.keys().get(self.list.draw(&seen).first).cloned();
            let top = |list: &List| first.as_deref().and_then(|key| list.top(key));
            let before = top(&self.list);
            for row in Self::drawn(page)? {
                if let Some(key) = row.id().strip_prefix("rows-") {
                    self.list.measure(key, height(&row));
                }
            }
            let after = top(&self.list);
            self.draw(page)?;
            if let (Some(before), Some(after)) = (before, after)
                && before != after
            {
                scroll(&scroller, (seen.top + after).saturating_sub(before));
            }
            Ok(())
        }
    }

    /// A list of five thousand rows, walked by keys, and a dialog that asks
    /// before one is deleted.
    fn rows(page: &Rc<Page>) -> Result<Rc<RefCell<Rows>>, JsValue> {
        let all: Vec<String> = (1..=ROWS).map(|at| at.to_string()).collect();
        let list = List::new("rows", Role::Listbox, all.clone(), 32);
        let mut list = list
            .map_err(|error| JsValue::from(error.to_string()))?
            .several();
        // A page that is come back to is made anew, and its list with it.
        let entry = entry(page)?;
        let top = left(page, &entry)?.map(|mark| {
            let seen = page
                .element("scroller")
                .map(|scroller| view(&scroller, 0).height);
            list.resume(&mark, seen.unwrap_or_default()).top
        });
        let rows = Rc::new(RefCell::new(Rows {
            list,
            all,
            filter: String::new(),
        }));
        rows.borrow().draw_at(page, top.unwrap_or_default())?;

        // The page is told that it is left by the first, and by the second
        // that it is hidden, which on a phone is often the last it hears.
        let targets: [(&EventTarget, &'static str); 2] = [
            (&page.window, "pagehide"),
            (&page.document, "visibilitychange"),
        ];
        for (target, event) in targets {
            let (page, rows, entry) = (Rc::clone(page), Rc::clone(&rows), entry.clone());
            keep(Listener::new(target, event, move |_| {
                if let Ok(rows) = rows.try_borrow() {
                    let _ = rows.keep(&page, &entry);
                }
            })?);
        }

        let scrolled = Rc::clone(&rows);
        page.on("scroller", "scroll", move |page, _| {
            scrolled.borrow_mut().measure(page)
        })?;

        let filtered = Rc::clone(&rows);
        page.on("filter", "input", move |page, _| {
            let filter = typed(&page.element("filter")?);
            filtered.borrow_mut().hold(page, filter)
        })?;

        // A row the focus came to by Tab is the active one. Where the list
        // is at work it is the list that moved the focus.
        let focused = Rc::clone(&rows);
        page.on("rows", "focusin", move |page, event| {
            let Ok(mut rows) = focused.try_borrow_mut() else {
                return Ok(());
            };
            let id = target(event);
            let key = id.strip_prefix("rows-").unwrap_or_default();
            if rows.list.active() == Some(key) || rows.list.go(key).is_none() {
                return Ok(());
            }
            rows.draw(page)
        })?;

        let walked = Rc::clone(&rows);
        page.on("rows", "keydown", move |page, event| {
            walk(page, &mut walked.borrow_mut(), event.unchecked_ref())
        })?;

        let ordered = Rc::clone(&rows);
        page.on("order", "change", move |page, _| {
            let mut rows = ordered.borrow_mut();
            rows.all.reverse();
            rows.show(page).map(|_| ())
        })?;

        let clicked = Rc::clone(&rows);
        page.on("rows", "click", move |page, event| {
            let id = target(event);
            let mut rows = clicked.borrow_mut();
            let key = id.strip_prefix("rows-").unwrap_or_default().to_owned();
            let moved = rows.list.go(&key);
            rows.go(page, moved)
        })?;
        Ok(rows)
    }

    /// Answers a key on the list: Enter chooses the row it is on and no other,
    /// the space bar that one too, and Shift those that are walked over. A step
    /// past the first row leads to the filter above it.
    fn walk(page: &Page, rows: &mut Rows, event: &KeyboardEvent) -> Done {
        let Some(pressed) = pressed(event) else {
            return Ok(());
        };
        let active = rows.list.active().map(str::to_owned);
        match (pressed.alone(), active) {
            (Some(Key::Enter), active) => rows.list.choose(active.as_deref()),
            (Some(Key::Space), Some(active)) => rows.list.toggle(&active),
            _ => {
                let seen = view(&page.element("scroller")?, 0).height;
                let Some(walked) = rows.list.press(pressed, seen) else {
                    return Ok(());
                };
                event.prevent_default();
                return match walked {
                    Walked::Past(Edge::Start) if !pressed.shift => page.focus("filter"),
                    Walked::Past(_) => Ok(()),
                    Walked::To(moved) => rows.go(page, Some(moved)),
                };
            }
        }
        event.prevent_default();
        rows.draw(page)
    }

    /// A list of links, which stay links: a row has the role, and the link in
    /// it the focus. A step past an end leads to what is beside the list.
    fn pages(page: &Rc<Page>) -> Done {
        let keys = ["first", "second", "third"].map(str::to_owned);
        let list = List::new("pages", Role::Links, keys.to_vec(), 24)
            .map_err(|error| JsValue::from(error.to_string()))?;
        let root = page.element("pages")?;
        for key in &keys {
            let link = page.document.create_element("a")?;
            link.set_id(&id("pages", key));
            link.set_attribute("href", &format!("#{key}"))?;
            link.set_text_content(Some(&format!("The {key} page")));
            let row = page.document.create_element("li")?;
            row.append_child(&link)?;
            root.append_child(&row)?;
        }
        let show = move |page: &Page, list: &List| -> Done {
            dress(&page.element("pages")?, &list.attributes())?;
            for key in list.keys() {
                let link = page.element(&id("pages", key))?;
                dress(&link, &list.link(key).unwrap_or_default())?;
                if let Some(row) = link.parent_element() {
                    dress(&row, &list.row(key).unwrap_or_default())?;
                }
            }
            Ok(())
        };
        show(page, &list)?;
        let list = Rc::new(RefCell::new(list));

        // A link the focus came to by Tab is the active one.
        let focused = Rc::clone(&list);
        page.on("pages", "focusin", move |page, event| {
            let Ok(mut list) = focused.try_borrow_mut() else {
                return Ok(());
            };
            let id = target(event);
            list.go(id.strip_prefix("pages-").unwrap_or_default());
            show(page, &list)
        })?;
        page.on("pages", "keydown", move |page, event| {
            let mut list = list.borrow_mut();
            let walked = pressed(event.unchecked_ref()).and_then(|key| list.press(key, 0));
            let Some(walked) = walked else {
                return Ok(());
            };
            event.prevent_default();
            match walked {
                Walked::To(moved) => {
                    show(page, &list)?;
                    page.focus(&moved.id)
                }
                Walked::Past(Edge::Start) => page.focus("delete"),
                Walked::Past(Edge::End) => page.focus("late"),
            }
        })
    }

    /// Content that comes some time after it was asked for. The focus goes to
    /// it only where the person did not go on in the meantime.
    fn late(page: &Rc<Page>) -> Done {
        let waiting = Rc::new(RefCell::new(None::<Timer>));
        let shared = Rc::clone(page);
        page.on("late", "click", move |page, _| {
            page.write("late-state", "It is on its way")?;
            page.element("late-title")?.set_attribute("hidden", "")?;
            let on = Rc::clone(&shared);
            let waited = Waited::from_here(&page.document);
            let timer = Timer::new(&page.window, LATE_MS, move || {
                let _ = come(&on, &waited);
            })?;
            *waiting.borrow_mut() = Some(timer);
            Ok(())
        })
    }

    /// Shows the content that was waited for since `waited`.
    fn come(page: &Page, waited: &Waited) -> Done {
        page.write("late-state", "It is there")?;
        page.element("late-title")?.remove_attribute("hidden")?;
        if waited.is_still_here(&page.document) {
            page.focus("late-title")?;
        }
        Ok(())
    }

    /// The dialog that asks before a row is deleted.
    fn dialog(page: &Rc<Page>, rows: &Rc<RefCell<Rows>>) -> Done {
        let ask = Dialog::new(
            "sure",
            Name::By("sure-title".to_owned()),
            Plan::new("title"),
        )
        .help("sure-help")
        .urgent()
        .first("sure-cancel");
        dress(&page.element("sure")?, &ask.attributes())?;
        let closing = ask.clone();
        page.on("delete", "click", move |page, _| page.open("sure", &ask))?;
        let deleted = Rc::clone(rows);
        page.on("sure", "close", move |page, _| {
            // After a deletion the focus goes to the next row. Otherwise the
            // browser gave it back to the button, or to the row on which the
            // dialog was asked for by its shortcut, where that is there.
            if page.answer("sure")? == "delete" {
                return deleted.borrow_mut().remove(page);
            }
            let there = page.document.active_element();
            if there.is_none_or(|active| active.tag_name() == "BODY") {
                let _ = closed(&page.document, &closing);
            }
            Ok(())
        })
    }

    /// Three tabs, which follow the direction the page is shown in.
    fn tabs(page: &Rc<Page>) -> Done {
        let keys = vec!["one".to_owned(), "two".to_owned(), "three".to_owned()];
        let made = Tabs::new("tabs", keys.clone(), Activation::Automatic)
            .map_err(|error| JsValue::from(error.to_string()))?;
        let tabs = Rc::new(RefCell::new(made));
        let show = move |page: &Page, tabs: &Tabs| -> Done {
            dress(&page.element("tabs")?, &tabs.attributes())?;
            for key in &keys {
                let tab = page.element(&format!("tabs-{key}"))?;
                dress(&tab, &tabs.tab(key).unwrap_or_default())?;
                let panel = page.element(&format!("tabs-{key}_panel"))?;
                dress(&panel, &tabs.panel(key, false).unwrap_or_default())?;
            }
            Ok(())
        };
        show(page, &tabs.borrow())?;
        let show = Rc::new(show);

        let (walked, drawn) = (Rc::clone(&tabs), Rc::clone(&show));
        page.on("tabs", "keydown", move |page, event| {
            let shown = direction(&page.window, &page.element("tabs")?);
            let mut tabs = walked.borrow_mut();
            *tabs = tabs.clone().along(Axis::Horizontal, shown);
            let turned = pressed(event.unchecked_ref()).and_then(|key| tabs.press(key));
            let Some(turned) = turned else {
                return Ok(());
            };
            event.prevent_default();
            drawn(page, &tabs)?;
            let _ = settle(&page.document, &Plan::new(&turned.focus));
            Ok(())
        })?;
        page.on("tabs", "click", move |page, event| {
            let id = target(event);
            let mut tabs = tabs.borrow_mut();
            if tabs
                .go(id.strip_prefix("tabs-").unwrap_or_default())
                .is_some()
            {
                show(page, &tabs)?;
            }
            Ok(())
        })
    }

    /// The name that is checked as it is typed, and what holds the time of it.
    struct Checked {
        asking: Asking<bool>,
        waiting: Option<Timer>,
        checking: Option<Timer>,
    }

    /// Shows what is known of the name, and says it where it is new.
    fn show_name(page: &Page, checked: &Checked, says: Option<State>) -> Done {
        let taken = checked.asking.good().map(|(_, taken)| *taken);
        let wrong = checked.asking.state() == State::Checked && taken == Some(true);
        let field = Field::new("name").helped().wrong(wrong).required();
        dress(&page.element("name")?, &field.control())?;
        page.write(
            "name-error",
            if wrong { "Somebody has that name" } else { "" },
        )?;
        page.write("name-state", checked.asking.state().name())?;
        match says {
            Some(State::Checking) => page.say("Checking the name"),
            Some(State::Checked) if wrong => page.say("Somebody has that name"),
            Some(State::Checked) => page.say("The name is free"),
            Some(State::Failed) => page.say("The name could not be checked"),
            _ => Ok(()),
        }
    }

    /// A field with a label, help and an error, asked about once the person
    /// pauses. A name with an `x` in it is taken, and one with a `?` is a
    /// question that nobody answers.
    fn name(page: &Rc<Page>) -> Done {
        let checked = Rc::new(RefCell::new(Checked {
            asking: Asking::new(PAUSE_MS),
            waiting: None,
            checking: None,
        }));
        let field = Field::new("name");
        dress(&page.element("name-label")?, &field.label())?;
        dress(&page.element("name-help")?, &field.help())?;
        dress(&page.element("name-error")?, &field.error())?;
        show_name(page, &checked.borrow(), None)?;
        let shared = Rc::clone(page);
        page.on("name", "input", move |page, event| {
            let text = typed(&page.element("name")?);
            let mut now = checked.borrow_mut();
            let does = now.asking.typed(&text, moment(event));
            if does.drops.is_some() {
                now.checking = None;
            }
            let due = now.asking.due_ms().unwrap_or(u64::MAX);
            let (asked, on) = (Rc::clone(&checked), Rc::clone(&shared));
            now.waiting = Some(Timer::new(&page.window, PAUSE_MS, move || {
                let _ = ask_name(&on, &asked, due);
            })?);
            show_name(page, &now, does.says)
        })
    }

    /// Asks the question that is due at `now_ms`, of a server that is made up.
    fn ask_name(page: &Rc<Page>, checked: &Rc<RefCell<Checked>>, now_ms: u64) -> Done {
        let mut now = checked.borrow_mut();
        let does = now.asking.tick(now_ms);
        if let Some((number, text)) = does.asks {
            let (answered, on) = (Rc::clone(checked), Rc::clone(page));
            now.checking = Some(Timer::new(&page.window, CHECK_MS, move || {
                let mut now = answered.borrow_mut();
                let does = if text.contains('?') {
                    now.asking.failed(number)
                } else {
                    now.asking.answered(number, text.contains('x'))
                };
                let _ = show_name(&on, &now, does.says);
            })?);
        }
        show_name(page, &now, does.says)
    }

    /// A link with a button that copies it, or has it selected and says so.
    fn invite(page: &Rc<Page>) -> Done {
        let shared = Rc::clone(page);
        page.on("copy", "click", move |page, _| {
            let field: HtmlElement = page.element("invite")?.unchecked_into();
            let copied = copy(&page.window, &typed(&field), Some(&field));
            let page = Rc::clone(&shared);
            wasm_bindgen_futures::spawn_local(async move {
                let (state, says) = match copied.await {
                    Ok(()) => ("copied", "The link is copied"),
                    Err(NotCopied { why, selected }) => (
                        why.name(),
                        if selected {
                            "The link is selected, for you to copy"
                        } else {
                            "The link could not be copied"
                        },
                    ),
                };
                let _ = page
                    .write("copy-state", state)
                    .and_then(|()| page.say(says));
            });
            Ok(())
        })
    }

    /// A text that is not saved, and the ways out of the page.
    fn text(page: &Rc<Page>) -> Done {
        let leaving = Rc::new(RefCell::new((Leaving::new(), None::<Listener>)));
        let ask = Dialog::new(
            "leave",
            Name::By("leave-title".to_owned()),
            Plan::new("title").or("text"),
        )
        .first("leave-stay");
        dress(&page.element("leave")?, &ask.attributes())?;

        let changed = Rc::clone(&leaving);
        page.on("text", "input", move |page, _| {
            let mut now = changed.borrow_mut();
            now.0.changed("text");
            if now.1.is_none() {
                now.1 = Some(ask_before_closing(&page.window)?);
            }
            page.write("text-state", "Not saved")
        })?;
        let saved = Rc::clone(&leaving);
        page.on("save", "click", move |page, _| {
            let mut now = saved.borrow_mut();
            now.0.saved("text");
            now.1 = None;
            page.write("text-state", "Saved")?;
            page.say("Saved")
        })?;
        let left = Rc::clone(&leaving);
        page.on("link", "click", move |page, event| {
            event.prevent_default();
            match left.borrow_mut().0.leave(Way::Link) {
                Leave::Stay { ask: true, .. } => page.open("leave", &ask),
                Leave::Stay { .. } | Leave::Browser => Ok(()),
                Leave::Go => page.say("You went on"),
            }
        })?;
        page.on("leave", "close", move |page, _| {
            let goes = page.answer("leave")? == "leave";
            let mut now = leaving.borrow_mut();
            if now.0.answered(goes).is_some() {
                now.1 = None;
                page.write("text-state", "Given up")?;
                page.say("You went on")?;
            }
            Ok(())
        })
    }

    /// What the shortcuts of this page do.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Does {
        Next,
        Delete,
        Save,
        Text,
        Turn,
    }

    /// The shortcuts, for a person at `on`.
    fn listed(on: Platform) -> Result<Shortcuts<Does, &'static str>, Error> {
        let read = |does, label, keys| {
            Ok::<_, Error>(Shortcut::new(does, label, "page", Keys::read(keys)?))
        };
        Shortcuts::new(
            on,
            1_000,
            vec![Scope::over("page"), Scope::alone("dialog")],
            vec![
                read(Does::Next, "Next message", "j")?
                    .or(Keys::read("Alt+ArrowDown")?)
                    .character(Spared::Setting)
                    .takes_over(),
                read(Does::Delete, "Delete the message", "Delete")?,
                read(Does::Save, "Save the text", "Primary+s")?.takes_over(),
                read(Does::Text, "Go to the text", "g t")?.character(Spared::Setting),
                read(Does::Turn, "Turn single letters off or on", "Escape")?,
            ],
        )
    }

    /// The table that lists the shortcuts, and what they do.
    fn shortcuts(page: &Rc<Page>, rows: Rc<RefCell<Rows>>, on: Platform) -> Done {
        let table = page.element("shortcuts")?;
        for one in page.shortcuts.borrow().help(on, &english) {
            let row = page.document.create_element("tr")?;
            let does = page.document.create_element("td")?;
            does.set_text_content(Some(&one.label));
            row.append_child(&does)?;
            for keys in one.keys {
                let shown = page.document.create_element("td")?;
                let key = page.document.create_element("kbd")?;
                key.set_attribute("aria-hidden", "true")?;
                key.set_text_content(Some(&keys.shown));
                let said = page.document.create_element("span")?;
                said.set_attribute("class", "said")?;
                said.set_text_content(Some(&keys.spoken));
                shown.append_child(&key)?;
                shown.append_child(&said)?;
                row.append_child(&shown)?;
            }
            table.append_child(&row)?;
        }
        let (asked, page) = (Rc::clone(page), Rc::clone(page));
        let there = Rc::clone(&rows);
        keep(listen(
            &asked.window.clone(),
            move |press, now_ms| {
                let mut shortcuts = asked.shortcuts.borrow_mut();
                let answer = shortcuts.press(press, now_ms);
                // With no message to go to, the key is the browser's.
                if answer == Answer::Act(Does::Next) && there.borrow().list.keys().is_empty() {
                    shortcuts.decline();
                    return Answer::Passed;
                }
                answer
            },
            move |does| {
                let _ = act(&page, &rows, does);
            },
        )?);
        Ok(())
    }

    fn act(page: &Page, rows: &RefCell<Rows>, does: Does) -> Done {
        let click = |id: &str| -> Done {
            page.element(id)?.unchecked_ref::<HtmlElement>().click();
            Ok(())
        };
        match does {
            Does::Next => {
                let mut rows = rows.borrow_mut();
                let walked = rows.list.step(Step::Next, 0);
                rows.go(page, walked.moved())
            }
            Does::Delete => click("delete"),
            Does::Save => click("save"),
            Does::Text => {
                let _ = settle(&page.document, &Plan::new("text"));
                Ok(())
            }
            Does::Turn => {
                let on = !page.letters.get();
                page.letters.set(on);
                for one in [Does::Next, Does::Text] {
                    page.shortcuts.borrow_mut().turn(&one, on);
                }
                page.say(if on {
                    "Single letters are on"
                } else {
                    "Single letters are off"
                })
            }
        }
    }

    /// Puts the parts on the page.
    ///
    /// # Errors
    ///
    /// What the browser threw, or that the page has no such element.
    #[wasm_bindgen(start)]
    pub fn start() -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("there is no window")?;
        let document = window.document().ok_or("there is no document")?;
        let on = platform(&window.navigator());
        let list = listed(on).map_err(|error| JsValue::from(error.to_string()))?;
        let page = Rc::new(Page {
            window,
            document,
            notices: RefCell::new(Notices::new()),
            shortcuts: RefCell::new(list),
            letters: Cell::new(true),
        });
        dress(&page.element("notices")?, &Urgency::Polite.region())?;
        let rows = rows(&page)?;
        dialog(&page, &rows)?;
        pages(&page)?;
        late(&page)?;
        tabs(&page)?;
        name(&page)?;
        invite(&page)?;
        text(&page)?;
        shortcuts(&page, rows, on)?;
        page.on("turn", "click", |page, _| {
            let root = page.element("page")?;
            let turned = if root.get_attribute("dir").as_deref() == Some("rtl") {
                "ltr"
            } else {
                "rtl"
            };
            root.set_attribute("dir", turned)
        })
    }
}

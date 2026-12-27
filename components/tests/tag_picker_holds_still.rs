//! While a deck form picker is open its list holds still: a press keeps the search and every
//! chip's place, an unpicked or cleared tag from outside the standard list keeps its chip until
//! the search changes or the picker closes, and Enter empties the search and shows its pick.

#![expect(
    clippy::unwrap_used,
    clippy::string_slice,
    reason = "a test: a control it cannot find, or an event it never sends, fails it"
)]

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use components::{DeckFormPickers, use_dialog_host, use_overlay_back_stack};
use dioxus::dioxus_core::{AttributeValue, ElementId, Mutation, Mutations};
use dioxus::document::{Document, Eval, NoOpDocument};
use dioxus::html::geometry::{ClientPoint, ElementPoint, PagePoint, ScreenPoint};
use dioxus::html::input_data::{MouseButton, MouseButtonSet};
use dioxus::html::{
    Code, FileData, FormValue, HasFileData, HasFormData, HasKeyboardData, HasMouseData,
    HtmlEventConverter, InteractionElementOffset, InteractionLocation, Key, Location, Modifiers,
    ModifiersInteraction, PlatformEventData, PointerInteraction,
};
use dioxus::prelude::*;
use zwipe_core::domain::card::oracle_tag::OracleTag;
use zwipe_core::domain::deck::DeckTagView;
use zwipe_ui::deck::pickers::Picker;
use zwipe_ui::screens::deck_form::{Action, Open, State};

/// The one event a test sends: a click, text typed into a field, or Enter in it.
#[derive(Clone)]
struct Sent(String);

impl InteractionLocation for Sent {
    fn client_coordinates(&self) -> ClientPoint {
        ClientPoint::zero()
    }
    fn screen_coordinates(&self) -> ScreenPoint {
        ScreenPoint::zero()
    }
    fn page_coordinates(&self) -> PagePoint {
        PagePoint::zero()
    }
}

impl InteractionElementOffset for Sent {
    fn element_coordinates(&self) -> ElementPoint {
        ElementPoint::zero()
    }
}

impl ModifiersInteraction for Sent {
    fn modifiers(&self) -> Modifiers {
        Modifiers::empty()
    }
}

impl PointerInteraction for Sent {
    fn trigger_button(&self) -> Option<MouseButton> {
        Some(MouseButton::Primary)
    }
    fn held_buttons(&self) -> MouseButtonSet {
        MouseButtonSet::empty()
    }
}

impl HasMouseData for Sent {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl HasFileData for Sent {
    fn files(&self) -> Vec<FileData> {
        Vec::new()
    }
}

impl HasFormData for Sent {
    fn value(&self) -> String {
        self.0.clone()
    }
    fn valid(&self) -> bool {
        true
    }
    fn values(&self) -> Vec<(String, FormValue)> {
        Vec::new()
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl HasKeyboardData for Sent {
    fn key(&self) -> Key {
        Key::Enter
    }
    fn code(&self) -> Code {
        Code::Enter
    }
    fn location(&self) -> Location {
        Location::Standard
    }
    fn is_auto_repeating(&self) -> bool {
        false
    }
    fn is_composing(&self) -> bool {
        false
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

struct Events;

/// The conversions of the event kinds no test sends.
macro_rules! never_sent {
    ($($convert:ident -> $data:ident),* $(,)?) => {
        $(fn $convert(&self, _: &PlatformEventData) -> dioxus::html::$data {
            unimplemented!("only clicks, typing and Enter are sent")
        })*
    };
}

impl HtmlEventConverter for Events {
    fn convert_mouse_data(&self, event: &PlatformEventData) -> MouseData {
        MouseData::new(event.downcast::<Sent>().unwrap().clone())
    }
    fn convert_form_data(&self, event: &PlatformEventData) -> FormData {
        FormData::new(event.downcast::<Sent>().unwrap().clone())
    }
    fn convert_keyboard_data(&self, event: &PlatformEventData) -> KeyboardData {
        KeyboardData::new(event.downcast::<Sent>().unwrap().clone())
    }

    never_sent! {
        convert_animation_data -> AnimationData,
        convert_cancel_data -> CancelData,
        convert_clipboard_data -> ClipboardData,
        convert_composition_data -> CompositionData,
        convert_drag_data -> DragData,
        convert_focus_data -> FocusData,
        convert_image_data -> ImageData,
        convert_media_data -> MediaData,
        convert_mounted_data -> MountedData,
        convert_pointer_data -> PointerData,
        convert_resize_data -> ResizeData,
        convert_scroll_data -> ScrollData,
        convert_selection_data -> SelectionData,
        convert_toggle_data -> ToggleData,
        convert_touch_data -> TouchData,
        convert_transition_data -> TransitionData,
        convert_visible_data -> VisibleData,
        convert_wheel_data -> WheelData,
    }
}

thread_local! {
    /// Every script the pickers ran.
    static SCRIPTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The form's model, for a test to close and open its picker by.
    static MODEL: RefCell<Option<Signal<State>>> = const { RefCell::new(None) };
}

/// A document that notes each script and answers none.
struct Noted;

impl Document for Noted {
    fn eval(&self, js: String) -> Eval {
        SCRIPTS.with_borrow_mut(|scripts| scripts.push(js.clone()));
        NoOpDocument.eval(js)
    }
}

/// Deck tags, and Oracle tags of which "artifact affinity" and "token maker" are outside the
/// standard list.
const TAGS: [&str; 6] = [
    "aggro",
    "artifact affinity",
    "burn",
    "ramp",
    "token maker",
    "tokens",
];

fn deck_tag(slug: &str) -> DeckTagView {
    DeckTagView {
        slug: slug.to_owned(),
        display_name: slug.to_owned(),
        description: String::new(),
        seed_otags: Vec::new(),
    }
}

fn oracle_tag(slug: &str) -> OracleTag {
    OracleTag {
        slug: slug.to_owned(),
        label: slug.to_owned(),
        description: None,
        parent_slugs: Vec::new(),
        curated: !["artifact affinity", "token maker"].contains(&slug),
    }
}

fn form(picker: Picker) -> Element {
    use_context_provider(|| {
        let document: Rc<dyn Document> = Rc::new(Noted);
        document
    });
    let stack = use_overlay_back_stack();
    use_context_provider(|| stack);
    let dialogs = use_dialog_host();
    use_context_provider(|| dialogs);
    let mut model = use_signal(|| {
        let mut state = State::new();
        let _ = state.update(Action::Load(Open::Create { seed: None }));
        let _ = state.update(Action::OpenPicker(picker));
        state
    });
    use_hook(|| MODEL.set(Some(model)));
    rsx! {
        DeckFormPickers {
            model,
            deck_tags: Some(TAGS.map(deck_tag).to_vec()),
            oracle_tags: Some(TAGS.map(oracle_tag).to_vec()),
            on_action: move |action| {
                let _ = model.write().update(action);
            },
            on_dictionary: |()| {},
        }
    }
}

/// An open picker, with the elements that listen for each kind of event.
struct Screen {
    dom: VirtualDom,
    listening: Vec<(String, ElementId)>,
    /// Each control's screen reader label, oldest first.
    named: Vec<(String, ElementId)>,
    /// Each clickable element with the text drawn after it, oldest first.
    worded: Vec<(String, ElementId)>,
}

impl Screen {
    fn open(picker: Picker) -> Self {
        dioxus::html::set_event_converter(Box::new(Events));
        SCRIPTS.take();
        let mut screen = Self {
            dom: VirtualDom::new_with_props(form, picker),
            listening: Vec::new(),
            named: Vec::new(),
            worded: Vec::new(),
        };
        let mut edits = Mutations::default();
        screen.dom.rebuild(&mut edits);
        screen.note(edits);
        screen.settle();
        screen
    }

    fn note(&mut self, edits: Mutations) {
        for edit in edits.edits {
            if let Mutation::NewEventListener { name, id } = edit {
                if name == "click" {
                    self.worded.push((String::new(), id));
                }
                self.listening.push((name, id));
            } else if let Mutation::CreateTextNode { value, .. } = edit {
                // A chip draws its texts last to first, right after it begins listening.
                if let Some((words, _)) = self.worded.last_mut() {
                    words.insert_str(0, &value.to_lowercase());
                }
            } else if let Mutation::SetAttribute {
                name: "aria-label",
                value: AttributeValue::Text(value),
                id,
                ..
            } = edit
            {
                self.named.push((value, id));
            }
        }
    }

    fn settle(&mut self) {
        for _ in 0..8 {
            let mut edits = Mutations::default();
            self.dom.process_events();
            self.dom.render_immediate(&mut edits);
            self.note(edits);
        }
    }

    fn send(&mut self, event: &str, target: ElementId, text: &str) {
        let data: Rc<dyn Any> = Rc::new(PlatformEventData::new(Box::new(Sent(text.to_owned()))));
        self.dom
            .runtime()
            .handle_event(event, Event::new(data, true), target);
        self.settle();
    }

    /// The element that last began listening for `event`.
    fn listener(&self, event: &str) -> ElementId {
        self.listening.iter().rfind(|(e, _)| e == event).unwrap().1
    }

    fn type_text(&mut self, text: &str) {
        self.send("input", self.listener("input"), text);
    }

    fn enter(&mut self) {
        self.send("keydown", self.listener("keydown"), "");
    }

    /// Presses the chip that says `tag`.
    fn press(&mut self, tag: &str) {
        let target = self
            .worded
            .iter()
            .rfind(|(words, _)| words.ends_with(tag))
            .unwrap()
            .1;
        self.send("click", target, "");
    }

    /// Presses the button labeled `label`.
    fn press_named(&mut self, label: &str) {
        let target = self.named.iter().rfind(|(l, _)| l == label).unwrap().1;
        self.send("click", target, "");
    }

    /// Each chip in order, with whether it is lit.
    fn chips(&self) -> Vec<(String, bool)> {
        dioxus_ssr::render(&self.dom)
            .split("class=\"tag-chip")
            .filter(|chip| chip.starts_with('"') || chip.starts_with(" picked"))
            .map(|chip| {
                let body = chip.split("</button>").next().unwrap();
                let words = &body[body.find('>').unwrap()..];
                let words: String = words
                    .split('<')
                    .filter_map(|part| part.split_once('>'))
                    .map(|(_, text)| text)
                    .collect();
                (words.to_lowercase(), chip.starts_with(" picked"))
            })
            .collect()
    }
}

/// `tags` as chips, `lit` ones lit.
fn with_lit(tags: &[&str], lit: &[&str]) -> Vec<(String, bool)> {
    tags.iter()
        .map(|tag| ((*tag).to_owned(), lit.contains(tag)))
        .collect()
}

#[test]
fn a_press_in_a_search_keeps_the_search_and_the_list() {
    for (picker, typed, found, pressed) in [
        (Picker::DeckTags, "to", ["token maker", "tokens"], "tokens"),
        (
            Picker::OracleTags,
            "to",
            ["token maker", "tokens"],
            "tokens",
        ),
        (
            Picker::Format,
            "standard",
            ["standard", "standard brawl"],
            "standard brawl",
        ),
    ] {
        let mut screen = Screen::open(picker);
        screen.type_text(typed);
        let mut before: Vec<String> = screen.chips().into_iter().map(|(tag, _)| tag).collect();
        before.sort();
        assert_eq!(before, found, "{picker:?} finds what was typed");
        let searched = screen.chips();
        for lit in [true, false, true] {
            screen.press(pressed);
            let want: Vec<(String, bool)> = searched
                .iter()
                .map(|(tag, _)| (tag.clone(), lit && tag == pressed))
                .collect();
            assert_eq!(screen.chips(), want, "{picker:?} pressed, lit: {lit}");
        }
    }
}

#[test]
fn enter_empties_the_search_and_scrolls_to_its_pick() {
    for picker in [Picker::DeckTags, Picker::OracleTags] {
        let mut screen = Screen::open(picker);
        // The second Enter lands on a tag already picked, which stays picked and shows too.
        for _ in 0..2 {
            screen.type_text("ram");
            assert!(
                !dioxus_ssr::render(&screen.dom).contains("data-enter-pick"),
                "{picker:?}: nothing is marked while a search is typed"
            );
            SCRIPTS.take();
            screen.enter();
            let whole: Vec<String> = screen.chips().into_iter().map(|(tag, _)| tag).collect();
            assert!(
                whole.len() > 1,
                "{picker:?}: the search is empty: {whole:?}"
            );
            assert!(
                screen.chips().contains(&("ramp".to_owned(), true)),
                "{picker:?}"
            );
            let html = dioxus_ssr::render(&screen.dom);
            let marked: Vec<&str> = html.split("data-enter-pick").skip(1).collect();
            assert_eq!(marked.len(), 1, "{picker:?}: one chip is marked");
            let words = marked[0].split("</button>").next().unwrap().to_lowercase();
            assert!(words.contains("ramp"), "{picker:?}: the pick is: {words}");
            assert!(
                SCRIPTS
                    .take()
                    .iter()
                    .any(|js| js.contains("[data-enter-pick]")),
                "{picker:?}: the list scrolls to it"
            );
        }
    }
}

/// iOS puts the body back at its top when the scroll beats the longer list to the screen, so the
/// script answers the body's scrolls, and lets go once the reader touches or types.
#[test]
fn enters_pick_is_shown_again_when_the_list_is_put_back() {
    let mut screen = Screen::open(Picker::DeckTags);
    screen.type_text("ram");
    SCRIPTS.take();
    screen.enter();
    let scripts = SCRIPTS.take();
    let js = scripts
        .iter()
        .find(|js| js.contains("[data-enter-pick]"))
        .unwrap();
    assert!(js.contains("box.addEventListener('scroll', show);"), "{js}");
    assert!(
        js.contains("box.removeEventListener('scroll', show);"),
        "{js}"
    );
    for act in ["touchstart", "pointerdown", "wheel", "keydown"] {
        assert!(js.contains(&format!("'{act}'")), "{act} lets go: {js}");
    }
    assert!(!js.contains("setTimeout"), "no timer: {js}");
}

/// The Oracle tags with a blank search: the standard ones, and `held` from outside them.
const HELD: [&str; 5] = ["aggro", "artifact affinity", "burn", "ramp", "tokens"];
const STANDARD: [&str; 4] = ["aggro", "burn", "ramp", "tokens"];

/// The Oracle tags picker with "artifact affinity", outside the standard list, picked.
fn with_an_outside_pick() -> Screen {
    let mut screen = Screen::open(Picker::OracleTags);
    screen.type_text("affin");
    screen.enter();
    assert_eq!(screen.chips(), with_lit(&HELD, &["artifact affinity"]));
    screen
}

#[test]
fn an_unpicked_tag_from_outside_the_list_keeps_its_place_and_takes_a_press_again() {
    let mut screen = with_an_outside_pick();
    screen.press("artifact affinity");
    assert_eq!(screen.chips(), with_lit(&HELD, &[]), "unpicked");
    screen.press("artifact affinity");
    assert_eq!(
        screen.chips(),
        with_lit(&HELD, &["artifact affinity"]),
        "picked again"
    );
}

#[test]
fn clear_leaves_every_chip_in_place() {
    let mut screen = with_an_outside_pick();
    screen.press("burn");
    screen.press_named("Clear oracle tags");
    assert_eq!(screen.chips(), with_lit(&HELD, &[]));
}

#[test]
fn a_kept_chip_goes_once_the_search_changes_or_the_picker_closes() {
    let mut screen = with_an_outside_pick();
    screen.press("artifact affinity");
    screen.type_text("bur");
    assert_eq!(screen.chips(), with_lit(&["burn"], &[]), "a new search");
    screen.type_text("");
    assert_eq!(screen.chips(), with_lit(&STANDARD, &[]), "and back");

    let mut screen = with_an_outside_pick();
    screen.press("artifact affinity");
    let mut model = MODEL.take().unwrap();
    for action in [Action::SavePicker, Action::OpenPicker(Picker::OracleTags)] {
        screen.dom.in_runtime(|| {
            let _ = model.write().update(action);
        });
        screen.settle();
    }
    assert_eq!(
        screen.chips(),
        with_lit(&STANDARD, &[]),
        "closed and opened"
    );
}

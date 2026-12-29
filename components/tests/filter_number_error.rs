//! A price box left holding text that is not a number turns red over a line that says what to
//! type, with no popup, until the text is fixed. The line grows in and shrinks out, so the
//! section around it eases to its new height.

#![expect(
    clippy::unwrap_used,
    reason = "a test: a control it cannot find, or an event it never sends, fails it"
)]

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use components::{CardFilterPanel, FILTER_CSS, use_dialog_host, use_overlay_back_stack};
use dioxus::dioxus_core::{AttributeValue, ElementId, Mutation, Mutations};
use dioxus::html::geometry::{ClientPoint, ElementPoint, PagePoint, ScreenPoint};
use dioxus::html::input_data::{MouseButton, MouseButtonSet};
use dioxus::html::{
    Code, FileData, FormValue, HasFileData, HasFocusData, HasFormData, HasKeyboardData,
    HasMouseData, HtmlEventConverter, InteractionElementOffset, InteractionLocation, Key, Location,
    Modifiers, ModifiersInteraction, PlatformEventData, PointerInteraction,
};
use dioxus::prelude::*;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_ui::filter::draft::SheetConfig;
use zwipe_ui::stores::catalog::Catalog;

/// The one event a test sends: a click, text typed into a box, Enter in it or leaving it.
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

impl HasFocusData for Sent {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

struct Events;

/// The conversions of the event kinds no test sends.
macro_rules! never_sent {
    ($($convert:ident -> $data:ident),* $(,)?) => {
        $(fn $convert(&self, _: &PlatformEventData) -> dioxus::html::$data {
            unimplemented!("only clicks, typing, Enter and leaving a box are sent")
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

    fn convert_focus_data(&self, event: &PlatformEventData) -> FocusData {
        FocusData::new(event.downcast::<Sent>().unwrap().clone())
    }

    never_sent! {
        convert_animation_data -> AnimationData,
        convert_cancel_data -> CancelData,
        convert_clipboard_data -> ClipboardData,
        convert_composition_data -> CompositionData,
        convert_drag_data -> DragData,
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
    /// The words of every toast the panel raised.
    static TOASTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn panel() -> Element {
    let stack = use_overlay_back_stack();
    use_context_provider(|| stack);
    let dialogs = use_dialog_host();
    use_context_provider(|| dialogs);
    let open = use_signal(|| true);
    let filter = use_signal(CardQueryBuilder::default);
    let catalog = use_signal(Catalog::default);
    rsx! {
        CardFilterPanel {
            open,
            filter,
            config: SheetConfig::default(),
            on_apply: |_| {},
            catalog,
            on_need: |_| {},
            on_toast: |toast: zwipe_ui::toast::Toast| TOASTS.with_borrow_mut(|t| t.push(toast.text)),
        }
    }
}

/// The filter panel, open, with the elements a test reaches.
struct Screen {
    dom: VirtualDom,
    listening: Vec<(String, ElementId)>,
    /// Each control's screen reader label, oldest first.
    named: Vec<(String, ElementId)>,
}

impl Screen {
    /// Opens the panel at its Price boxes.
    fn at_price() -> Self {
        dioxus::html::set_event_converter(Box::new(Events));
        TOASTS.take();
        let mut screen = Self {
            dom: VirtualDom::new(panel),
            listening: Vec::new(),
            named: Vec::new(),
        };
        let mut edits = Mutations::default();
        screen.dom.rebuild(&mut edits);
        screen.note(edits);
        screen.settle();
        // A section's header listens for clicks and keys both.
        let headers: Vec<ElementId> = screen
            .listening
            .iter()
            .filter(|(event, id)| {
                event == "click" && screen.listening.contains(&("keydown".to_owned(), *id))
            })
            .map(|(_, id)| *id)
            .collect();
        for header in headers {
            screen.send("click", header, "");
            if screen.html().contains(">USD<") {
                break;
            }
        }
        let html = screen.html();
        assert!(
            html.contains(">USD<"),
            "no section holds the price boxes: {html}"
        );
        screen
    }

    fn note(&mut self, edits: Mutations) {
        for edit in edits.edits {
            if let Mutation::NewEventListener { name, id } = edit {
                self.listening.push((name, id));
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
            .handle_event(event, Event::new(data, /* propagates */ true), target);
        self.settle();
    }

    /// The box labeled `label`.
    fn field(&self, label: &str) -> ElementId {
        self.named.iter().rfind(|(l, _)| l == label).unwrap().1
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn red_boxes(&self) -> usize {
        self.html().matches("input-error").count()
    }

    /// Whether the line shows, one on its way out not counted.
    fn says(&self, line: &str) -> bool {
        let html = self.html();
        html.contains(line) && !html.contains(r#"data-leaving="true""#)
    }
}

const LINE: &str = "Enter a price like 2.50";

#[tokio::test]
async fn a_bad_price_is_marked_at_its_box_until_it_is_fixed() {
    let mut screen = Screen::at_price();
    let max = screen.field("Max");
    screen.send("input", max, "1.2.3");
    assert_eq!(screen.red_boxes(), 0, "marked while still typing");
    screen.send("blur", max, "");
    assert_eq!(screen.red_boxes(), 1, "{}", screen.html());
    assert!(screen.says(LINE), "{}", screen.html());
    let html = screen.html();
    assert!(
        html.find(LINE) < html.find(">USD<"),
        "the line sits over the currency chips"
    );
    assert!(
        html.contains(r#"class="entry-ease" data-entering="true""#),
        "{html}"
    );

    screen.send("input", max, "1.2.");
    screen.send("input", max, "1.2.4");
    assert_eq!(screen.red_boxes(), 1, "another bad price keeps the mark");
    screen.send("input", max, "1.2");
    assert_eq!(screen.red_boxes(), 0, "{}", screen.html());
    assert!(!screen.says(LINE), "{}", screen.html());
    assert_eq!(TOASTS.take(), [""; 0], "no popup");
}

#[tokio::test]
async fn enter_on_a_bad_price_marks_it_too() {
    let mut screen = Screen::at_price();
    let min = screen.field("Min");
    screen.send("input", min, "1..2");
    screen.send("keydown", min, "");
    assert_eq!(screen.red_boxes(), 1, "{}", screen.html());
    assert!(screen.says(LINE), "{}", screen.html());
    assert_eq!(TOASTS.take(), [""; 0], "no popup");
}

impl Screen {
    fn is_open(&self) -> bool {
        self.html().contains("bottom-sheet show")
    }

    /// Presses the dock's `label` button.
    fn press(&mut self, label: &str) {
        let button = self.field(label);
        self.send("click", button, "");
    }

    /// Shuts every section: a header's press opens its own in place of the open one, and its next
    /// press shuts it.
    fn shut_sections(&mut self) {
        let header = self
            .listening
            .iter()
            .find(|(event, id)| {
                event == "click" && self.listening.contains(&("keydown".to_owned(), *id))
            })
            .unwrap()
            .1;
        for _ in 0..2 {
            if self.section_is_open() {
                self.send("click", header, "");
            }
        }
        assert!(!self.section_is_open(), "{}", self.html());
        assert!(!self.html().contains(">USD<"), "the price boxes are gone");
    }

    fn section_is_open(&self) -> bool {
        self.html().contains(r#"aria-expanded="true""#)
    }
}

#[tokio::test]
async fn apply_waits_for_a_bad_price() {
    let mut screen = Screen::at_price();
    let min = screen.field("Min");
    screen.send("input", min, "2");
    screen.send("blur", min, "");
    let max = screen.field("Max");
    screen.send("input", max, "1.2.3");
    screen.press("Apply");
    assert!(screen.is_open(), "{}", screen.html());
    assert_eq!(screen.red_boxes(), 1, "{}", screen.html());
    assert!(screen.says(LINE), "{}", screen.html());
    assert_eq!(TOASTS.take(), [""; 0], "no popup");

    screen.send("input", max, "12");
    assert_eq!(screen.red_boxes(), 0, "{}", screen.html());
    screen.press("Apply");
    assert!(!screen.is_open(), "a fixed price applies");
    assert_eq!(TOASTS.take(), [""; 0], "no popup");
}

#[tokio::test]
async fn apply_opens_the_shut_section_that_holds_a_bad_price() {
    let mut screen = Screen::at_price();
    let max = screen.field("Max");
    screen.send("input", max, "1.2.3");
    screen.send("blur", max, "");
    screen.shut_sections();
    screen.press("Apply");
    assert!(screen.is_open(), "{}", screen.html());
    assert!(screen.section_is_open(), "{}", screen.html());
    assert_eq!(screen.red_boxes(), 1, "{}", screen.html());
    assert!(screen.says(LINE), "{}", screen.html());
    assert!(screen.html().contains("1.2.3"), "the box keeps its text");
}

#[tokio::test]
async fn a_cleared_price_no_longer_holds_apply_back() {
    let mut screen = Screen::at_price();
    let min = screen.field("Min");
    screen.send("input", min, "2");
    screen.send("blur", min, "");
    let max = screen.field("Max");
    screen.send("input", max, "1.2.3");
    screen.press("Apply");
    assert!(screen.is_open());
    screen.send("input", max, "");
    assert_eq!(screen.red_boxes(), 0, "{}", screen.html());
    screen.press("Apply");
    assert!(!screen.is_open(), "an empty box applies");
}

#[tokio::test]
async fn reset_clears_the_bad_price_and_its_line() {
    let mut screen = Screen::at_price();
    let max = screen.field("Max");
    screen.send("input", max, "1.2.3");
    screen.press("Apply");
    assert_eq!(screen.red_boxes(), 1, "{}", screen.html());
    screen.press("Reset");
    assert_eq!(screen.red_boxes(), 0, "{}", screen.html());
    assert!(!screen.html().contains(LINE), "{}", screen.html());
    assert!(!screen.html().contains("1.2.3"), "{}", screen.html());
}

#[test]
fn the_line_keeps_its_gap_inside_what_grows() {
    assert!(
        FILTER_CSS.contains(".filter-group > * + :not(.picks-ease, .entry-ease) {"),
        "the gap outside the line would jump"
    );
    assert!(FILTER_CSS.contains(".filter-group > .entry-ease .message-error {\n  padding-top"));
}

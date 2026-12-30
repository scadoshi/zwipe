//! The deck form's Price target left holding text that is not a number turns red over the filter's
//! line, until the text is fixed. Enter over it sends nothing and asks for the line to be shown.

#![expect(
    clippy::unwrap_used,
    reason = "a test: a control it cannot find, or an event it never sends, fails it"
)]

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use components::{DeckFields, SCREENS_CSS};
use dioxus::dioxus_core::{AttributeValue, ElementId, Mutation, Mutations};
use dioxus::html::geometry::{ClientPoint, ElementPoint, PagePoint, ScreenPoint};
use dioxus::html::input_data::{MouseButton, MouseButtonSet};
use dioxus::html::{
    FileData, FormValue, HasFileData, HasFocusData, HasFormData, HasMouseData, HtmlEventConverter,
    InteractionElementOffset, InteractionLocation, Modifiers, ModifiersInteraction,
    PlatformEventData, PointerInteraction,
};
use dioxus::prelude::*;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::deck_form::{Action, Effect, Open, State};

/// The one event a test sends: a click, text typed into a box, leaving it or submitting the form.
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
            unimplemented!("only clicks, typing, leaving a box and submitting are sent")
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
        convert_keyboard_data -> KeyboardData,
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
    /// What the form asked its screen to do.
    static ASKED: RefCell<Vec<Effect>> = const { RefCell::new(Vec::new()) };
}

/// Create's form with a name in it, its actions run on the model as a screen runs them.
fn form() -> Element {
    use_context_provider(|| Signal::new(None::<HintTopic>));
    let mut model = use_signal(|| {
        let mut state = State::new();
        let _ = state.update(Action::Load(Open::Create { seed: None }));
        let _ = state.update(Action::SetName("Atraxa".to_owned()));
        state
    });
    let name = use_signal(|| "Atraxa".to_owned());
    rsx! {
        DeckFields {
            model,
            name,
            on_action: move |action| {
                let effects = model.write().update(action);
                ASKED.with_borrow_mut(|asked| asked.extend(effects));
            },
            on_swipe: |_| {},
        }
    }
}

/// The form, with the elements a test reaches.
struct Screen {
    dom: VirtualDom,
    form: Option<ElementId>,
    price: Option<ElementId>,
}

impl Screen {
    fn open() -> Self {
        dioxus::html::set_event_converter(Box::new(Events));
        ASKED.take();
        let mut screen = Self {
            dom: VirtualDom::new(form),
            form: None,
            price: None,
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
                if name == "submit" {
                    self.form = Some(id);
                }
            } else if let Mutation::SetAttribute {
                name: "aria-label",
                value: AttributeValue::Text(value),
                id,
                ..
            } = edit
                && value == "Price target"
            {
                self.price = Some(id);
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

    fn type_price(&mut self, text: &str) {
        self.send("input", self.price.unwrap(), text);
    }

    fn leave_price(&mut self) {
        self.send("blur", self.price.unwrap(), "");
    }

    /// Enter in a field, which submits the form.
    fn enter(&mut self) {
        self.send("submit", self.form.unwrap(), "");
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    /// Whether the box is red over its line, a line on its way out not counted.
    fn is_marked(&self) -> bool {
        let html = self.html();
        let red = html.contains(r#"class="input input-error""#);
        let line = html.contains(LINE) && !html.contains(r#"data-leaving="true""#);
        assert_eq!(red, line, "the box and its line go together: {html}");
        red
    }
}

const LINE: &str = "Enter a price like 2.50";

#[tokio::test]
async fn a_bad_price_is_marked_once_the_box_is_left() {
    let mut screen = Screen::open();
    screen.type_price("1.2.3");
    assert!(!screen.is_marked(), "marked while still typing");
    screen.leave_price();
    assert!(screen.is_marked(), "{}", screen.html());
    let html = screen.html();
    assert!(
        html.find(">TIX<") < html.find(LINE),
        "the line sits under the box and its currencies: {html}"
    );

    screen.type_price("1.2.4");
    assert!(screen.is_marked(), "another bad price keeps the mark");
    screen.type_price("1.2");
    assert!(!screen.is_marked(), "{}", screen.html());
}

#[tokio::test]
async fn an_empty_box_or_a_zero_is_not_marked() {
    let mut screen = Screen::open();
    for text in ["", "0", "2.50"] {
        screen.type_price(text);
        screen.leave_price();
        assert!(!screen.is_marked(), "{text:?}: {}", screen.html());
    }
}

#[tokio::test]
async fn enter_over_a_bad_price_marks_it_and_sends_nothing() {
    let mut screen = Screen::open();
    screen.type_price("2..5");
    screen.enter();
    assert!(screen.is_marked(), "{}", screen.html());
    let asked = ASKED.take();
    assert!(
        matches!(asked.as_slice(), [Effect::ShowPriceError]),
        "{asked:?}"
    );

    screen.type_price("2.5");
    screen.enter();
    let asked = ASKED.take();
    assert!(
        matches!(asked.as_slice(), [Effect::CreateDeck { .. }]),
        "{asked:?}"
    );
}

#[test]
fn the_line_keeps_its_gap_inside_what_grows() {
    assert!(SCREENS_CSS.contains(
        ".deck-form .form-field > .entry-ease .message-error {\n    padding-top: var(--space-2);"
    ));
}

#[test]
fn the_fields_hold_still_while_a_save_is_out() {
    /// The form's opening tag, with Save pressed or not.
    fn form_tag(save: bool) -> String {
        #[component]
        fn Fields(save: bool) -> Element {
            use_context_provider(|| Signal::new(None::<HintTopic>));
            let model = use_signal(|| {
                let mut state = State::new();
                let _ = state.update(Action::Load(Open::Create { seed: None }));
                let _ = state.update(Action::SetName("Atraxa".to_owned()));
                if save {
                    let _ = state.update(Action::Save);
                }
                state
            });
            let name = use_signal(|| "Atraxa".to_owned());
            rsx! { DeckFields { model, name, on_action: |_| {}, on_swipe: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(Fields, FieldsProps { save });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let (_, form) = html.split_once("<form").unwrap();
        form.split_once('>').unwrap().0.to_owned()
    }
    let saving = form_tag(true);
    assert!(saving.contains("inert"), "{saving}");
    let open = form_tag(false);
    assert!(!open.contains("inert"), "{open}");
}

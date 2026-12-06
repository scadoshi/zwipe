//! A details drawer's edge: which side it sits on, the class and pull that side takes, and when a
//! closed drawer changing edge jumps there instead of sliding.

#[test]
fn a_drawer_on_the_left_edge_pulls_left() {
    use components::DrawerEdge;
    assert_eq!(DrawerEdge::default(), DrawerEdge::Right);
    assert_eq!(DrawerEdge::Right.class(), "");
    assert_eq!(DrawerEdge::Left.class(), " drawer-left");
    assert_eq!(DrawerEdge::Left.pull(), orangui::Pull::Left);
    assert_eq!(DrawerEdge::Right.pull(), orangui::Pull::Right);
}

#[test]
fn a_left_drawer_sheet_carries_its_edge_class() {
    use components::{DrawerEdge, DrawerSheet};
    use dioxus::prelude::*;
    fn app() -> Element {
        let open = use_signal(|| true);
        rsx! {
            DrawerSheet {
                open,
                on_close: |()| {},
                every_width: true,
                edge: DrawerEdge::Left,
                "body"
            }
        }
    }
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("bottom-sheet show sheet-pulls drawer-every-width drawer-left"),
        "{html}"
    );
    assert!(
        html.contains("sheet-handle sheet-handle-left"),
        "its handle on the inner edge: {html}"
    );
}

#[test]
fn a_closed_drawer_changing_edge_jumps_there_with_no_slide() {
    use components::DrawerEdge;
    assert!(
        DrawerEdge::Left.jumps(DrawerEdge::Right, false),
        "closed, now on the left, last shown on the right"
    );
    assert!(
        !DrawerEdge::Right.jumps(DrawerEdge::Right, false),
        "the same edge"
    );
    assert!(
        !DrawerEdge::Left.jumps(DrawerEdge::Right, true),
        "an open drawer eases"
    );
}

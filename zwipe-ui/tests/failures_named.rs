//! A failed clear of the commander maybeboard is named by its model, and an undone quantity
//! change goes out as one, so the app can say the undo failed.

use uuid::Uuid;
use zwipe_ui::screens::commander_maybeboard::CLEAR_FAILED;
use zwipe_ui::screens::deck_cards::Op;
use zwipe_ui::screens::suggested_commanders::State;

#[test]
fn a_failed_skip_reads_well_without_the_card() {
    assert_eq!(
        State::new().skip_failed(Uuid::nil()),
        "Couldn't skip that commander"
    );
    assert_eq!(CLEAR_FAILED, "Couldn't clear your maybeboard");
}

#[test]
fn an_undone_quantity_change_reports_as_a_quantity_change() {
    assert_eq!(Op::UndoQuantity.name(), Op::ChangeQuantity.name());
}

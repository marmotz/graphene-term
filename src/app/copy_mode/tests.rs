use super::*;

const A: PaneId = PaneId(1);
const B: PaneId = PaneId(2);

#[test]
fn the_pane_with_the_keyboard_enters_the_mode_with_it() {
    assert_eq!(follow(true, None, Some(A), false), Follow::Enter(A));
    assert_eq!(follow(true, None, None, false), Follow::Refuse);
    assert_eq!(follow(false, None, Some(A), false), Follow::Keep);
    assert_eq!(follow(true, Some(A), Some(A), true), Follow::Keep);
}

#[test]
fn the_pane_leaves_the_mode_and_is_reset_when_something_else_ended_it() {
    // The mode ended by itself: no pane is touched.
    assert_eq!(
        follow(false, Some(A), Some(A), true),
        Follow::Leave {
            pane: A,
            reset: false
        }
    );
    let leave = Follow::Leave {
        pane: A,
        reset: true,
    };
    // Another pane or tab has the keyboard.
    assert_eq!(follow(true, Some(A), Some(B), true), leave);
    // The settings, a menu or a dialog.
    assert_eq!(follow(true, Some(A), None, true), leave);
    // The pane was resized or closed.
    assert_eq!(follow(true, Some(A), Some(A), false), leave);
}

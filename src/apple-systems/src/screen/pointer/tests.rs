use super::*;

#[test]
fn a_finger_is_on_the_screen_while_the_left_button_is_down() {
    let mut finger = Pointing::on(System::Ios);
    let place = (0.5, 0.25);
    assert_eq!(finger.moves(place), None);
    assert_eq!(finger.button(BTN_LEFT + 1, true, place), None);
    let down = finger.button(BTN_LEFT, true, place);
    assert_eq!(down, Some(Input::Touch(Touch::Down, 0.5, 0.25)));
    let moves = finger.moves(place);
    assert_eq!(moves, Some(Input::Touch(Touch::Moves, 0.5, 0.25)));
    let up = finger.button(BTN_LEFT, false, place);
    assert_eq!(up, Some(Input::Touch(Touch::Up, 0.5, 0.25)));
    assert_eq!(finger.wheel(15.0, 15.0), Some(Input::Wheel(-15.0, 0.0)));
}

#[test]
fn a_macs_mouse_moves_without_a_button_and_has_five() {
    let mut mouse = Pointing::on(System::MacosArm64);
    let place = (0.5, 0.25);
    assert_eq!(mouse.moves(place), Some(Input::Mouse(0, 0.5, 0.25)));
    for (code, down, buttons) in [
        (BTN_LEFT, true, 1),
        (BTN_LEFT + 1, true, 3),
        (BTN_LEFT, false, 2),
        (BTN_LEFT + 4, true, 18),
    ] {
        let input = mouse.button(code, down, place);
        assert_eq!(input, Some(Input::Mouse(buttons, 0.5, 0.25)));
    }
    assert_eq!(mouse.button(BTN_LEFT + 5, true, place), None);
    assert_eq!(mouse.wheel(15.0, 0.0), Some(Input::Wheel(3.0, 0.0)));
    assert_eq!(mouse.wheel(0.0, 0.0), None);
}

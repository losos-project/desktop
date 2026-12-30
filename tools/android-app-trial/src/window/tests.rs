use super::*;

#[test]
fn one_colour_is_no_picture() {
    let mut ppm = b"P6\n40 25\n255\n".to_vec();
    ppm.extend([7; 3000]);
    assert!(!Window::has_picture(&ppm));
    let end = ppm.len();
    ppm[end - 1] = 9;
    assert!(Window::has_picture(&ppm));
    assert!(!Window::has_picture(b""));
}

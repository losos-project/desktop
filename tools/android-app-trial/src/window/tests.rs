use super::*;

/// 100 by 100 pixels of one colour, but for `others` down column `column`.
fn window(column: usize, others: usize) -> Vec<u8> {
    let mut pixels = vec![[7_u8; 3]; 10_000];
    for row in 0..others {
        pixels[(row + 2) * 100 + column] = [9; 3];
    }
    let mut ppm = b"P6\n100 100\n255\n".to_vec();
    ppm.extend(pixels.as_flattened());
    ppm
}

#[test]
fn one_colour_is_no_picture() {
    assert!(!Window::has_picture(&window(50, 0)));
    assert!(!Window::has_picture(&window(50, 9)));
    assert!(Window::has_picture(&window(50, 10)));
    assert!(!Window::has_picture(b""));
}

#[test]
fn a_line_at_the_edge_is_no_picture() {
    assert!(!Window::has_picture(&window(99, 96)));
    assert!(Window::has_picture(&window(97, 96)));
}

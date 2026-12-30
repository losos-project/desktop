use super::Window;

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

#[test]
fn a_window_is_a_view_of_the_app() {
    let view = |id: &str, visible: bool| {
        serde_json::json!({
            "name": "Calculator", "app_id": id, "shell": "xdg_shell", "visible": visible,
            "rect": {"x": 1200, "y": 10}, "window_rect": {"x": 0, "y": 0, "width": 300, "height": 200},
        })
    };
    let tree = serde_json::json!({"nodes": [
        {"nodes": [view("a", false), view("xdg-desktop-portal-gtk", true)]},
        {"floating_nodes": [view("a", true)]},
    ]});
    let mut windows = Vec::new();
    Window::collect(&tree, &mut windows);
    let [window] = windows.as_slice() else {
        panic!("{windows:?}");
    };
    assert_eq!((window.x, window.width), (1200, 80));
}

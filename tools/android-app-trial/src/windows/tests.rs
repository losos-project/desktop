use super::*;

#[test]
fn androids_own_windows_about_an_app_are_told_from_the_apps() {
    let windows = "Window #0 Window{1a u0 Application Error: org.a}:\n  mAttrs={(0,0)}\n\
                   Window #1 Window{2b u0 org.b/org.b.Main}:\n    fl=LAYOUT_IN_SCREEN SECURE\n\
                   Window #2 Window{3c u0 org.c/org.c.InsecureView}:\n    fl=LAYOUT_IN_SCREEN\n\
                   Window #3 Window{4d u0 Splash Screen org.d.debug}:\n    fl=LAYOUT_IN_SCREEN\n";
    let windows = Windows::new(windows.to_owned());
    assert!(windows.tell_a_stop("org.a"));
    assert!(!windows.tell_a_stop("org.b"));
    assert!(windows.hide("org.b"));
    assert!(!windows.hide("org.c"));
    assert!(windows.show_a_start("org.d.debug"));
    assert!(!windows.show_a_start("org.d"));
    assert!(!windows.show_a_start("org.c"));
}

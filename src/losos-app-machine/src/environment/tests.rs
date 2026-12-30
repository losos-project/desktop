use super::*;

#[test]
fn an_app_is_told_of_the_desktop_and_not_of_keys() {
    for kept in ["LC_TIME", "WAYLAND_DISPLAY", "XDG_ACTIVATION_TOKEN"] {
        assert!(Environment::keeps(kept));
    }
    for hidden in ["GITHUB_TOKEN", "SSH_AUTH_SOCK", "DISPLAY", "PULSE_SERVER"] {
        assert!(!Environment::keeps(hidden));
    }
}

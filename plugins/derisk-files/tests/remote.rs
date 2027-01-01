//! Whether Flatpak checks a remote's signatures.

use derisk_files::Remote;

#[test]
fn a_remote_is_checked_unless_its_settings_say_otherwise() {
    for (config, checked) in [
        (
            "[core]\nmode=x\n\n[remote \"losos\"]\nurl=oci+https://x/\n",
            true,
        ),
        ("[remote \"losos\"]\ngpg-verify=true\n", true),
        ("[remote \"losos\"]\ngpg-verify = true\n", true),
        ("[remote \"losos\"]\ngpg-verify=false\n", false),
        ("[remote \"losos\"]\n gpg-verify = 0\n", false),
        // Another remote's settings are its own.
        (
            "[remote \"other\"]\ngpg-verify=false\n[remote \"losos\"]\n",
            true,
        ),
        (
            "[remote \"losos\"]\n[remote \"other\"]\ngpg-verify=false\n",
            true,
        ),
        // The same group twice is one group.
        (
            "[remote \"losos\"]\n[core]\n[remote \"losos\"]\ngpg-verify=false\n",
            false,
        ),
        ("[remote \"losos-app\"]\n", false),
        ("", false),
    ] {
        assert_eq!(
            Remote::in_config(config).is_checked("losos"),
            checked,
            "{config}"
        );
    }
}

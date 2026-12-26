use super::*;

/// What `args` and `input` have homectl do for someone in `member_of`, on a
/// computer with a `networkmanager` group and a password age.
fn homectl(args: &[&str], input: &str, member_of: &[&str]) -> Vec<String> {
    let member_of: Vec<String> = member_of.iter().map(ToString::to_string).collect();
    let age = PasswordAge::parse("password.max_age_days = 365\npassword.warn_days = 14\n");
    Order::parse(args, input).ok().unwrap().homectl_args(
        &member_of,
        &["networkmanager".to_owned()],
        &age,
    )
}

fn refused(args: &[&str], input: &str) -> bool {
    Order::parse(args, input).is_err()
}

#[test]
fn a_new_account_has_the_computers_groups_and_password_age() {
    let args = homectl(
        &["create", "bob", "standard"],
        " Bob Novák \ncorrect horse\n",
        &[],
    );
    let expected = [
        "create",
        "bob",
        "--real-name=Bob Novák",
        "--member-of=networkmanager",
        "--password-change-max=365d",
        "--password-change-warn=14d",
    ];
    assert_eq!(args, expected);
    let args = homectl(&["create", "bob", "administrator"], "Bob\nsecret", &[]);
    assert!(args.contains(&"--member-of=wheel,networkmanager".to_owned()));
    assert_eq!(PasswordAge::parse("").homectl_args(), [""; 0]);
}

#[test]
fn a_weak_password_is_homeds_reason_and_not_a_question() {
    assert!(homed::asks_again("Password too weak: it is too short"));
    let warned = "Quality checks (Password too weak: it is too short), proceeding anyway.";
    assert!(!homed::asks_again(warned));
}

#[test]
fn the_password_is_only_what_was_typed() {
    let order = Order::parse(&["create", "bob", "standard"], "Bob\n correct horse \n");
    let Ok(Order {
        change: Change::Create { password, .. },
        ..
    }) = order
    else {
        panic!("not a new account");
    };
    assert_eq!(password, " correct horse ");
}

#[test]
fn a_change_goes_to_homeds_copy_and_keeps_other_groups() {
    let renamed = homectl(&["rename", "bob"], "Bob King\n", &["wheel"]);
    assert_eq!(
        renamed,
        ["update", "bob", "--offline", "--real-name=Bob King"]
    );
    let raised = homectl(&["administrator", "bob"], "", &["games", "networkmanager"]);
    let groups = "--member-of=wheel,games,networkmanager";
    assert_eq!(raised, ["update", "bob", "--offline", groups]);
    // An account from before the group gets it with the role.
    let lowered = homectl(&["standard", "bob"], "", &["wheel"]);
    let groups = "--member-of=networkmanager";
    assert_eq!(lowered, ["update", "bob", "--offline", groups]);
}

#[test]
fn nothing_but_a_name_a_password_and_a_role_is_taken() {
    for user in [
        "",
        "-H",
        "--identity=/tmp/a",
        "a b",
        "a/b",
        "ada@home",
        "9a",
    ] {
        assert!(refused(&["administrator", user], ""), "{user}");
        assert!(
            refused(&["create", user, "standard"], "Ada\nsecret"),
            "{user}"
        );
    }
    assert!(refused(&["administrator", &"a".repeat(32)], ""));
    for role in ["wheel", "disk", ""] {
        assert!(refused(&["create", "ada", role], "Ada\nsecret"), "{role}");
    }
    for input in [
        "",
        "Ada",
        "Ada\n",
        "Ada\n\n",
        "\nsecret",
        "A:b\nsecret",
        "Ada\nse\ncret",
    ] {
        assert!(refused(&["create", "ada", "standard"], input), "{input:?}");
    }
    for name in ["", " \n", "Ada:0:0", "Ada\nKing", "Ada\u{1b}[2J"] {
        assert!(refused(&["rename", "ada"], name), "{name:?}");
    }
    assert!(refused(
        &["create", "ada", "standard", "--storage=directory"],
        "Ada\nsecret"
    ));
    assert!(refused(&["remove", "ada"], ""));
    assert!(refused(&[], ""));
}

#[test]
fn a_service_keeps_its_name() {
    let units = std::env::temp_dir().join(format!("losos-account-{}", std::process::id()));
    std::fs::create_dir_all(&units).unwrap();
    std::fs::write(units.join("ollama.service"), "").unwrap();
    std::fs::write(units.join("switch@.service"), "").unwrap();
    let taken = ["ollama", "switch", "ada"].map(|name| Order::is_service(name, &units));
    std::fs::remove_dir_all(&units).unwrap();
    assert_eq!(taken, [true, true, false]);
}

use super::Permission;

#[test]
fn the_command_decides() {
    for (command, given) in [
        (vec!["true"], true),
        (vec!["false"], false),
        (vec!["/no/such/program"], true),
        (vec!["/dev/null"], false),
        (vec![], true),
    ] {
        let command = command.into_iter().map(Into::into).collect();
        assert_eq!(Permission::new(command).given(), given);
    }
}

use super::*;

#[test]
fn only_units_that_are_up_count() {
    let said = "ControlGroup=/user.slice/app.slice/puredarwin.service\n\
                Id=puredarwin.service\nActiveState=active\n\n\
                ControlGroup=\nId=linux-system@ubuntu.service\nActiveState=inactive\n\n\
                ControlGroup=/user.slice/x\nId=linux-system@fedora.service\nActiveState=deactivating\n";
    let units = Running::parse(said);
    assert_eq!(units.len(), 1);
    let group = Cgroup::named("/user.slice/app.slice/puredarwin.service");
    assert_eq!(units["puredarwin.service"], group);
    assert!(Running::parse("").is_empty());
}

use super::*;

#[test]
fn orders_are_read() {
    assert_eq!(
        Order::parse(&["open", "--with", "a.desktop", "--always", "a.md", "b.md"]),
        Some(Order::Open {
            files: vec!["a.md", "b.md"],
            with: Some("a.desktop"),
            always: true
        })
    );
    assert_eq!(
        Order::parse(&["in", "ubuntu", "writer", "a.md"]),
        Some(Order::In(System::Ubuntu, "writer", Some("a.md")))
    );
    assert_eq!(Order::parse(&["open"]), None);
    assert_eq!(Order::parse(&["busy", "dos"]), None);
}

use super::*;

#[test]
fn a_request_is_where_an_app_expects_it() {
    let path = Portal::request_path(":1.42", "token");
    assert_eq!(path, "/org/freedesktop/portal/desktop/request/1_42/token");
}

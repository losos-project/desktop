use super::*;

/// What a service would read of `arguments`.
fn sent(arguments: Vec<Var>) -> Vec<Arg> {
    // SAFETY: `args` borrows the tuple, which nothing else has. It is
    // floating, so this gives back the only reference.
    unsafe {
        let tuple = Var::Tuple(arguments).to_gvariant();
        let read = args(tuple);
        g_variant_unref(tuple);
        read
    }
}

#[test]
fn values_arrive_as_they_were_sent() {
    let read = sent(vec![
        Var::U32(7),
        Var::Str("text".into()),
        Var::Strings(vec!["a".into(), "b".into()]),
        Var::Dict(vec![("key".into(), Var::U32(1))]),
        Var::Array("(us)", Vec::new()),
    ]);
    let expected = [
        Arg::U32(7),
        Arg::Str("text".into()),
        Arg::Strings(vec!["a".into(), "b".into()]),
        Arg::Dict(vec![("key".into(), Arg::U32(1))]),
        Arg::Other,
    ];
    assert_eq!(read, expected);
}

#[test]
#[should_panic(expected = "is not a D-Bus type")]
fn an_array_of_no_type_is_refused() {
    sent(vec![Var::Array("(u", Vec::new())]);
}

#[test]
#[should_panic(expected = "an item of an array")]
fn an_array_with_an_item_of_another_type_is_refused() {
    sent(vec![Var::Array("u", vec![Var::Bool(true)])]);
}

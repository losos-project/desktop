use super::Token;

/// A token's text for `day`, with parts of these lengths.
fn text(day: &str, randomizer: usize, signature: usize) -> String {
    format!("{day}.{}.{}", "r".repeat(randomizer), "s".repeat(signature))
}

#[test]
fn a_token_counts_on_its_day_and_in_its_month() {
    let checked = Token::check(&format!("2026-12-31\n{}", text("2026-12-31", 43, 342)));
    let lines: Vec<&str> = checked.lines().collect();
    assert_eq!(lines[0], "token");
    assert_eq!((lines[1].len(), lines[2].len()), (43, 342));
    assert_eq!(lines[3], "losos-ping 2026-12-31");
    assert_eq!(lines[4], "pings:2026-12,pings:2026-12-31");
}

#[test]
fn anything_else_is_refused() {
    for (input, answer) in [
        (text("2026-12-30", 43, 342), "bad day"),
        (text("2027-01-01", 43, 342), "bad day"),
        (text("2026-12-31", 42, 342), "bad token"),
        (text("2026-12-31", 43, 343), "bad token"),
        (text("2026-12-31", 43, 342) + ".x", "bad token"),
        (text("2026-12-31", 43, 342).replace('s', "="), "bad token"),
        (String::new(), "bad token"),
    ] {
        assert_eq!(Token::check(&format!("2026-12-31\n{input}")), answer);
    }
    assert_eq!(Token::check("2026-12-31"), "bad token");
    assert_eq!(Token::check("2026-13-31\nx"), "bad date");
}

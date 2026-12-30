//! How long the sign may be up.

use super::*;

#[test]
fn a_slow_start_is_given_half_an_hour() {
    assert_eq!(Sign::after(Duration::ZERO), Sign::Shown);
    assert_eq!(Sign::after(Duration::from_mins(29)), Sign::Shown);
    assert_eq!(Sign::after(Duration::from_mins(30)), Sign::Stays);
}

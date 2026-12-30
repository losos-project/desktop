use super::*;

#[test]
fn describes_its_one_address() {
    let record = Network::record();
    assert_eq!(record[..4], [10, 0, 2, 15]);
    assert_eq!(record[12..], [0, 0, 0, 39]);
}

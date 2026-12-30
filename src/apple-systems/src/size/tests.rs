use super::Size;

#[test]
fn reads_in_megabytes_then_gigabytes() {
    assert_eq!(Size(198_970_145).to_string(), "198 MB");
    assert_eq!(Size(8_471_603_200).to_string(), "8.4 GB");
}

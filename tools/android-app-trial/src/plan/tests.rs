use super::*;

#[test]
fn every_app_is_in_one_job() {
    let apps = ["a", "b", "c"].map(str::to_owned);
    let matrix = Plan::divide(&apps, 2).unwrap();
    assert_eq!(
        matrix,
        r#"{"include":[{"apps":"a c","number":1},{"apps":"b","number":2}]}"#
    );
    assert!(Plan::divide(&[], 3).is_err());
}

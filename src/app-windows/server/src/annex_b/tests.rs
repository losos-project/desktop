use super::*;

#[test]
fn lengths_become_start_codes_after_the_parameter_sets() {
    let sets = [vec![0x67, 1], vec![0x68]];
    let units = [0, 0, 0, 2, 0x65, 9, 0, 0, 0, 1, 0x41];
    assert_eq!(
        AnnexB::picture(&sets, &units),
        [0, 0, 0, 1, 0x67, 1, 0, 0, 0, 1, 0x68, 0, 0, 0, 1, 0x65, 9, 0, 0, 0, 1, 0x41]
    );
}

#[test]
fn a_unit_that_is_cut_short_is_left_out() {
    let units = [0, 0, 0, 1, 0x41, 0, 0, 0, 9, 0x41];
    assert_eq!(AnnexB::picture(&[], &units), [0, 0, 0, 1, 0x41]);
    assert_eq!(AnnexB::picture(&[], &[0, 0, 0]).len(), 0);
}

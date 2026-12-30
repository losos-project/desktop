use super::Fit;

#[test]
fn a_picture_keeps_its_shape() {
    let wide = Fit::of((100, 200), (400, 400));
    assert_eq!(
        (wide.width, wide.height, wide.left, wide.above),
        (200, 200, 50, 0)
    );
    let tall = Fit::of((100, 100), (300, 600));
    assert_eq!(
        (tall.width, tall.height, tall.left, tall.above),
        (100, 200, 0, 50)
    );
    let same = Fit::of((780, 1688), (390, 844));
    assert_eq!((same.width, same.height, same.left), (780, 1688, 0));
}

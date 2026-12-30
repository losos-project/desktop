use super::*;

#[test]
fn reads_pictures_between_other_records() {
    let mut said = Vec::new();
    said.extend(Input::record(*b"IDSR", [1, 2, 3, 0])[..16].iter());
    for number in [2_u32, 1, 9] {
        if number == 2 {
            said.extend(b"IDFB");
        }
        said.extend(number.to_le_bytes());
    }
    said.extend([1, 2, 3, 4, 5, 6, 7, 8]);
    let picture = Said::read(&mut said.as_slice()).unwrap();
    let expected = Picture {
        width: 2,
        height: 1,
        pixels: vec![3, 2, 1, 4, 7, 6, 5, 8],
    };
    assert_eq!(picture, Said::Shows(expected));
    let huge = [b"IDFB".as_slice(), &[255; 12]].concat();
    assert!(Said::read(&mut huge.as_slice()).is_err());
}

#[test]
fn writes_records_of_the_length_ikernel_reads() {
    let touch = Input::Touch(Touch::Up, 0.5, 1.0).bytes();
    assert_eq!((&touch[..4], touch[8], touch.len()), (&b"IDTC"[..], 2, 20));
    let mouse = Input::Mouse(2, 0.5, 1.0).bytes();
    assert_eq!((&mouse[..4], mouse[4], mouse[8]), (&b"IDPT"[..], 2, 1));
    let back = Input::Remote(Remote::Back, true).bytes();
    assert_eq!((&back[..4], back[4], back[8]), (&b"IDKY"[..], 7, 0x29));
    assert_eq!(Input::Side(true).bytes().len(), 20);
    assert_eq!(Input::Keyboard.bytes().len(), 8 + 180);
}

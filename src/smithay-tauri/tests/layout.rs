use smithay_tauri::layout::{Rect, tile, work_area};

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

fn assert_inside(rects: &[Rect], area: Rect) {
    for rect in rects {
        assert!(rect.x >= area.x, "{rect:?} starts left of {area:?}");
        assert!(rect.y >= area.y, "{rect:?} starts above {area:?}");
        assert!(
            rect.x + rect.w <= area.x + area.w,
            "{rect:?} extends right of {area:?}"
        );
        assert!(
            rect.y + rect.h <= area.y + area.h,
            "{rect:?} extends below {area:?}"
        );
    }
}

fn assert_non_overlapping(rects: &[Rect]) {
    for (index, a) in rects.iter().enumerate() {
        for b in &rects[index + 1..] {
            assert!(!overlaps(*a, *b), "{a:?} overlaps {b:?}");
        }
    }
}

#[test]
fn zero_windows_is_empty() {
    assert!(
        tile(
            Rect {
                x: 0,
                y: 0,
                w: 1920,
                h: 1080
            },
            0,
            8
        )
        .is_empty()
    );
}

#[test]
fn one_window_is_the_area_inset_by_the_gap() {
    let area = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };

    assert_eq!(
        tile(area, 1, 8),
        vec![Rect {
            x: 8,
            y: 8,
            w: 1904,
            h: 1064,
        }]
    );
}

#[test]
fn counts_match_the_requested_window_count() {
    let area = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };

    for count in 0..=8 {
        assert_eq!(tile(area, count, 8).len(), count);
    }
}

#[test]
fn master_is_left_and_stack_is_right() {
    let area = Rect {
        x: 0,
        y: 0,
        w: 100,
        h: 60,
    };

    assert_eq!(
        tile(area, 2, 0),
        vec![
            Rect {
                x: 0,
                y: 0,
                w: 50,
                h: 60,
            },
            Rect {
                x: 50,
                y: 0,
                w: 50,
                h: 60,
            },
        ]
    );

    assert_eq!(
        tile(area, 3, 0),
        vec![
            Rect {
                x: 0,
                y: 0,
                w: 50,
                h: 60,
            },
            Rect {
                x: 50,
                y: 0,
                w: 50,
                h: 30,
            },
            Rect {
                x: 50,
                y: 30,
                w: 50,
                h: 30,
            },
        ]
    );
}

#[test]
fn tiled_rects_stay_inside_and_do_not_overlap() {
    let area = Rect {
        x: -100,
        y: 25,
        w: 1920,
        h: 1080,
    };

    for count in 1..=10 {
        for gap in [0, 1, 4, 8, 16] {
            let rects = tile(area, count, gap);
            assert_eq!(rects.len(), count);
            assert_inside(&rects, area);
            assert_non_overlapping(&rects);

            for rect in rects {
                assert!(rect.w >= 1, "width below 1: {rect:?}");
                assert!(rect.h >= 1, "height below 1: {rect:?}");
            }
        }
    }
}

#[test]
fn remainder_pixels_go_to_the_last_rect() {
    let area = Rect {
        x: 0,
        y: 0,
        w: 101,
        h: 103,
    };

    assert_eq!(
        tile(area, 4, 0),
        vec![
            Rect {
                x: 0,
                y: 0,
                w: 50,
                h: 103,
            },
            Rect {
                x: 50,
                y: 0,
                w: 51,
                h: 34,
            },
            Rect {
                x: 50,
                y: 34,
                w: 51,
                h: 34,
            },
            Rect {
                x: 50,
                y: 68,
                w: 51,
                h: 35,
            },
        ]
    );

    let rects = tile(area, 4, 2);
    let last = rects.last().expect("four rects");
    assert_eq!(last.h, 31);
    assert_eq!(last.y + last.h, area.y + area.h - 2);
}

#[test]
fn no_pixels_are_lost_without_gaps() {
    let area = Rect {
        x: 7,
        y: 11,
        w: 101,
        h: 103,
    };

    for count in 1..=8 {
        let rects = tile(area, count, 0);
        let total: i64 = rects
            .iter()
            .map(|rect| i64::from(rect.w) * i64::from(rect.h))
            .sum();
        assert_eq!(total, i64::from(area.w) * i64::from(area.h));
    }
}

#[test]
fn reserve_is_clamped_to_the_output_width() {
    let output = Rect {
        x: 10,
        y: 20,
        w: 100,
        h: 50,
    };

    assert_eq!(work_area(output, -5), output);
    assert_eq!(work_area(output, 0), output);
    assert_eq!(
        work_area(output, 30),
        Rect {
            x: 40,
            y: 20,
            w: 70,
            h: 50,
        }
    );
    assert_eq!(
        work_area(output, 100),
        Rect {
            x: 110,
            y: 20,
            w: 0,
            h: 50,
        }
    );
    assert_eq!(
        work_area(output, 150),
        Rect {
            x: 110,
            y: 20,
            w: 0,
            h: 50,
        }
    );
}

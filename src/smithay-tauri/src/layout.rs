//! Pure tiling geometry.

/// An axis-aligned rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Shrinks the output by a left reserve, clamped to its width.
pub fn work_area(output: Rect, reserve_left: i32) -> Rect {
    let max = output.w.max(0);
    let reserve = reserve_left.clamp(0, max);
    Rect {
        x: output.x + reserve,
        y: output.y,
        w: output.w - reserve,
        h: output.h,
    }
}

/// Splits an area into one master and a vertical stack.
pub fn tile(area: Rect, count: usize, gap: i32) -> Vec<Rect> {
    if count == 0 {
        return Vec::new();
    }

    let gap = gap.max(0);
    if count == 1 {
        return vec![inset(area, gap)];
    }

    let master_w = area.w / 2;
    let master = Rect {
        x: area.x,
        y: area.y,
        w: master_w,
        h: area.h,
    };
    let stack = Rect {
        x: area.x + master_w,
        y: area.y,
        w: area.w - master_w,
        h: area.h,
    };

    let mut rects = Vec::with_capacity(count);
    rects.push(inset(master, gap));

    let stack_count = count - 1;
    let stack_count_i32 = match i32::try_from(stack_count) {
        Ok(value) => value,
        Err(_) => i32::MAX,
    };
    let base_h = area.h / stack_count_i32;
    let mut y = area.y;

    for index in 0..stack_count {
        let h = if index + 1 == stack_count {
            area.y.saturating_add(area.h).saturating_sub(y)
        } else {
            base_h
        };
        rects.push(inset(
            Rect {
                x: stack.x,
                y,
                w: stack.w,
                h,
            },
            gap,
        ));
        y = y.saturating_add(h);
    }

    rects
}

fn inset(rect: Rect, gap: i32) -> Rect {
    let w = rect.w.max(1);
    let h = rect.h.max(1);
    let x_offset = gap.min(w.saturating_sub(1));
    let y_offset = gap.min(h.saturating_sub(1));

    Rect {
        x: rect.x.saturating_add(x_offset),
        y: rect.y.saturating_add(y_offset),
        w: w.saturating_sub(gap.saturating_mul(2)).max(1).min(w),
        h: h.saturating_sub(gap.saturating_mul(2)).max(1).min(h),
    }
}

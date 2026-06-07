use super::*;

pub(super) struct ScrollbarGeometry {
    pub(super) track: Bounds<Pixels>,
    pub(super) thumb: Bounds<Pixels>,
}

pub(super) fn scrollbar_reserved_width() -> Pixels {
    px(14.)
}

pub(super) fn scrollbar_geometry(
    bounds: Bounds<Pixels>,
    scroll_y: Pixels,
    max_scroll_y: Pixels,
) -> Option<ScrollbarGeometry> {
    if max_scroll_y <= px(0.) || bounds.size.height <= px(0.) {
        return None;
    }

    let margin = px(2.);
    let width = px(8.);
    let right = bounds.right() - margin;
    let track = Bounds::from_corners(
        point(right - width, bounds.top() + margin),
        point(right, bounds.bottom() - margin),
    );
    if track.size.height <= px(0.) {
        return None;
    }

    let content_height = bounds.size.height + max_scroll_y;
    let thumb_height = (track.size.height * (bounds.size.height / content_height))
        .max(px(24.))
        .min(track.size.height);
    let travel = (track.size.height - thumb_height).max(px(0.));
    let thumb_top = track.top()
        + if travel > px(0.) {
            travel * (scroll_y / max_scroll_y)
        } else {
            px(0.)
        };

    Some(ScrollbarGeometry {
        track,
        thumb: Bounds::new(
            point(track.left(), thumb_top),
            size(track.size.width, thumb_height),
        ),
    })
}

pub(super) fn point_in_bounds(point: Point<Pixels>, bounds: Bounds<Pixels>) -> bool {
    point.x >= bounds.left()
        && point.x <= bounds.right()
        && point.y >= bounds.top()
        && point.y <= bounds.bottom()
}

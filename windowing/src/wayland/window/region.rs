use geometry::Rect;

/// Every pixel that `rects` touch, for an input region.
pub(super) fn touched_pixels(rects: &[Rect]) -> impl Iterator<Item = Rect> {
    rects
        .iter()
        .filter(|rect| !rect.size.is_empty())
        .map(|rect| rect.snap_out(1.0))
}

/// The pixels that `rects` cover completely, for an opaque region. What is behind a partly covered
/// pixel still shows through, so the compositor must not skip it.
pub(super) fn covered_pixels(rects: &[Rect]) -> impl Iterator<Item = Rect> {
    rects
        .iter()
        .map(snap_in)
        .filter(|rect| !rect.size.is_empty())
}

fn snap_in(rect: &Rect) -> Rect {
    let (min_x, min_y) = (rect.min_x().ceil(), rect.min_y().ceil());
    Rect::from_xywh(
        min_x,
        min_y,
        rect.max_x().floor() - min_x,
        rect.max_y().floor() - min_y,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_input_region_covers_every_pixel_its_elements_touch() {
        let elements = [
            Rect::from_xywh(10.4, 0.0, 20.4, 30.0),
            Rect::from_xywh(-0.4, 2.4, 3.1, 4.4),
            Rect::from_xywh(0.2, 0.2, 0.2, 0.2),
            Rect::from_xywh(5.0, 6.0, 7.0, 8.0),
        ];
        assert_eq!(
            touched_pixels(&elements).collect::<Vec<_>>(),
            [
                Rect::from_xywh(10.0, 0.0, 21.0, 30.0),
                Rect::from_xywh(-1.0, 2.0, 4.0, 5.0),
                Rect::from_xywh(0.0, 0.0, 1.0, 1.0),
                Rect::from_xywh(5.0, 6.0, 7.0, 8.0),
            ]
        );
    }

    #[test]
    fn an_element_without_an_area_takes_no_input() {
        let collapsed = [
            Rect::from_xywh(10.4, 20.0, 0.0, 30.0),
            Rect::from_xywh(10.0, 20.4, 30.0, 0.0),
        ];
        assert_eq!(touched_pixels(&collapsed).count(), 0);
    }

    #[test]
    fn an_opaque_region_leaves_out_pixels_that_are_partly_covered() {
        let opaque = [
            Rect::from_xywh(10.4, 0.0, 20.4, 30.0),
            Rect::from_xywh(-1.6, 2.4, 4.3, 4.4),
            Rect::from_xywh(5.0, 6.0, 7.0, 8.0),
        ];
        assert_eq!(
            covered_pixels(&opaque).collect::<Vec<_>>(),
            [
                Rect::from_xywh(11.0, 0.0, 19.0, 30.0),
                Rect::from_xywh(-1.0, 3.0, 3.0, 3.0),
                Rect::from_xywh(5.0, 6.0, 7.0, 8.0),
            ]
        );
    }

    #[test]
    fn an_opaque_area_that_covers_no_whole_pixel_is_left_out() {
        let slivers = [
            Rect::from_xywh(10.4, 0.0, 0.8, 30.0),
            Rect::from_xywh(0.0, 10.4, 30.0, 0.2),
        ];
        assert_eq!(covered_pixels(&slivers).count(), 0);
    }
}

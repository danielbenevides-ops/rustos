//! Geometry utilities for accessibility

use crate::types::{Point, Rect, Size};

/// Calculate intersection of two rectangles
pub fn intersect_rects(a: &Rect, b: &Rect) -> Option<Rect> {
    let x1 = a.x.max(b.x);
    let y1 = a.y.max(b.y);
    let x2 = (a.x + a.width as i32).min(b.x + b.width as i32);
    let y2 = (a.y + a.height as i32).min(b.y + b.height as i32);

    if x1 < x2 && y1 < y2 {
        Some(Rect::new(x1, y1, (x2 - x1) as u32, (y2 - y1) as u32))
    } else {
        None
    }
}

/// Calculate union of two rectangles
pub fn union_rects(a: &Rect, b: &Rect) -> Rect {
    let x1 = a.x.min(b.x);
    let y1 = a.y.min(b.y);
    let x2 = (a.x + a.width as i32).max(b.x + b.width as i32);
    let y2 = (a.y + a.height as i32).max(b.y + b.height as i32);
    Rect::new(x1, y1, (x2 - x1) as u32, (y2 - y1) as u32)
}

/// Calculate bounding box of multiple rectangles
pub fn bounding_box(rects: &[Rect]) -> Option<Rect> {
    if rects.is_empty() {
        return None;
    }

    let mut result = rects[0];
    for rect in &rects[1..] {
        result = union_rects(&result, rect);
    }
    Some(result)
}

/// Check if point is in rectangle
pub fn point_in_rect(point: &Point, rect: &Rect) -> bool {
    point.x >= rect.x &&
    point.x < rect.x + rect.width as i32 &&
    point.y >= rect.y &&
    point.y < rect.y + rect.height as i32
}

/// Check if rectangle contains another
pub fn rect_contains(a: &Rect, b: &Rect) -> bool {
    a.x <= b.x &&
    a.y <= b.y &&
    a.x + a.width as i32 >= b.x + b.width as i32 &&
    a.y + a.height as i32 >= b.y + b.height as i32
}

/// Check if rectangles overlap
pub fn rects_overlap(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.width as i32 &&
    a.x + a.width as i32 > b.x &&
    a.y < b.y + b.height as i32 &&
    a.y + a.height as i32 > b.y
}

/// Get center point of rectangle
pub fn rect_center(rect: &Rect) -> Point {
    Point::new(
        rect.x + rect.width as i32 / 2,
        rect.y + rect.height as i32 / 2,
    )
}

/// Get rectangle from center and size
pub fn rect_from_center(center: &Point, size: &Size) -> Rect {
    Rect::new(
        center.x - size.width as i32 / 2,
        center.y - size.height as i32 / 2,
        size.width,
        size.height,
    )
}

/// Scale rectangle around center
pub fn scale_rect(rect: &Rect, factor: f32) -> Rect {
    let center = rect_center(rect);
    let new_width = (rect.width as f32 * factor) as u32;
    let new_height = (rect.height as f32 * factor) as u32;
    rect_from_center(&center, &Size::new(new_width, new_height))
}

/// Translate rectangle
pub fn translate_rect(rect: &Rect, dx: i32, dy: i32) -> Rect {
    Rect::new(rect.x + dx, rect.y + dy, rect.width, rect.height)
}

/// Inset rectangle
pub fn inset_rect(rect: &Rect, inset: i32) -> Rect {
    Rect::new(
        rect.x + inset,
        rect.y + inset,
        rect.width.saturating_sub(inset as u32 * 2),
        rect.height.saturating_sub(inset as u32 * 2),
    )
}

/// Expand rectangle
pub fn expand_rect(rect: &Rect, expand: i32) -> Rect {
    Rect::new(
        rect.x - expand,
        rect.y - expand,
        rect.width.saturating_add(expand as u32 * 2),
        rect.height.saturating_add(expand as u32 * 2),
    )
}

/// Clamp rectangle to bounds
pub fn clamp_rect(rect: &Rect, bounds: &Rect) -> Rect {
    let mut result = *rect;

    if result.x < bounds.x {
        result.x = bounds.x;
    }
    if result.y < bounds.y {
        result.y = bounds.y;
    }
    if result.x + result.width as i32 > bounds.x + bounds.width as i32 {
        result.width = (bounds.x + bounds.width as i32 - result.x) as u32;
    }
    if result.y + result.height as i32 > bounds.y + bounds.height as i32 {
        result.height = (bounds.y + bounds.height as i32 - result.y) as u32;
    }

    result
}

/// Calculate distance between two points
pub fn distance(a: &Point, b: &Point) -> f32 {
    let dx = (a.x - b.x) as f32;
    let dy = (a.y - b.y) as f32;
    (dx * dx + dy * dy).sqrt()
}

/// Calculate Manhattan distance
pub fn manhattan_distance(a: &Point, b: &Point) -> u32 {
    ((a.x - b.x).abs() + (a.y - b.y).abs()) as u32
}

/// Lerp between two points
pub fn lerp_point(a: &Point, b: &Point, t: f32) -> Point {
    Point::new(
        (a.x as f32 + (b.x - a.x) as f32 * t) as i32,
        (a.y as f32 + (b.y - a.y) as f32 * t) as i32,
    )
}

/// Lerp between two rectangles
pub fn lerp_rect(a: &Rect, b: &Rect, t: f32) -> Rect {
    let x = (a.x as f32 + (b.x - a.x) as f32 * t) as i32;
    let y = (a.y as f32 + (b.y - a.y) as f32 * t) as i32;
    let width = (a.width as f32 + (b.width as i32 - a.width as i32) as f32 * t) as u32;
    let height = (a.height as f32 + (b.height as i32 - a.height as i32) as f32 * t) as u32;
    Rect::new(x, y, width, height)
}

/// Snap point to grid
pub fn snap_to_grid(point: &Point, grid_size: u32) -> Point {
    Point::new(
        ((point.x as f32 / grid_size as f32).round() * grid_size as f32) as i32,
        ((point.y as f32 / grid_size as f32).round() * grid_size as f32) as i32,
    )
}

/// Snap rectangle to grid
pub fn snap_rect_to_grid(rect: &Rect, grid_size: u32) -> Rect {
    let top_left = snap_to_grid(&Point::new(rect.x, rect.y), grid_size);
    let bottom_right = snap_to_grid(
        &Point::new(rect.x + rect.width as i32, rect.y + rect.height as i32),
        grid_size,
    );
    Rect::new(
        top_left.x,
        top_left.y,
        (bottom_right.x - top_left.x).abs() as u32,
        (bottom_right.y - top_left.y).abs() as u32,
    )
}

/// Get quadrant of point relative to rectangle center
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quadrant {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
}

pub fn get_quadrant(point: &Point, rect: &Rect) -> Quadrant {
    let center = rect_center(rect);

    if point.x < center.x && point.y < center.y {
        Quadrant::TopLeft
    } else if point.x >= center.x && point.y < center.y {
        Quadrant::TopRight
    } else if point.x < center.x && point.y >= center.y {
        Quadrant::BottomLeft
    } else if point.x >= center.x && point.y >= center.y {
        Quadrant::BottomRight
    } else {
        Quadrant::Center
    }
}

/// Direction from one point to another
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
    UpLeft,
    UpRight,
    DownLeft,
    DownRight,
    None,
}

pub fn get_direction(from: &Point, to: &Point) -> Direction {
    let dx = to.x - from.x;
    let dy = to.y - from.y;

    if dx == 0 && dy == 0 {
        return Direction::None;
    }

    let adx = dx.abs();
    let ady = dy.abs();

    if adx > ady {
        if dx > 0 {
            if ady > 0 {
                Direction::Right
            } else {
                Direction::Right
            }
        } else {
            Direction::Left
        }
    } else if ady > adx {
        if dy > 0 {
            Direction::Down
        } else {
            Direction::Up
        }
    } else {
        if dx > 0 && dy > 0 {
            Direction::DownRight
        } else if dx > 0 && dy < 0 {
            Direction::UpRight
        } else if dx < 0 && dy > 0 {
            Direction::DownLeft
        } else {
            Direction::UpLeft
        }
    }
}

/// Rotate point around center
pub fn rotate_point(point: &Point, center: &Point, angle_degrees: f32) -> Point {
    let angle_rad = angle_degrees.to_radians();
    let cos = angle_rad.cos();
    let sin = angle_rad.sin();

    let dx = point.x - center.x;
    let dy = point.y - center.y;

    let new_x = (dx as f32 * cos - dy as f32 * sin) as i32 + center.x;
    let new_y = (dx as f32 * sin + dy as f32 * cos) as i32 + center.y;

    Point::new(new_x, new_y)
}

/// Rotate rectangle around center
pub fn rotate_rect(rect: &Rect, center: &Point, angle_degrees: f32) -> Rect {
    let corners = [
        Point::new(rect.x, rect.y),
        Point::new(rect.x + rect.width as i32, rect.y),
        Point::new(rect.x, rect.y + rect.height as i32),
        Point::new(rect.x + rect.width as i32, rect.y + rect.height as i32),
    ];

    let rotated: Vec<Point> = corners.iter()
        .map(|c| rotate_point(c, center, angle_degrees))
        .collect();

    let min_x = rotated.iter().map(|p| p.x).min().unwrap();
    let max_x = rotated.iter().map(|p| p.x).max().unwrap();
    let min_y = rotated.iter().map(|p| p.y).min().unwrap();
    let max_y = rotated.iter().map(|p| p.y).max().unwrap();

    Rect::new(
        min_x,
        min_y,
        (max_x - min_x) as u32,
        (max_y - min_y) as u32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_intersect_rects() {
        let a = Rect::new(0, 0, 100, 100);
        let b = Rect::new(50, 50, 100, 100);
        let result = intersect_rects(&a, &b);
        assert_eq!(result, Some(Rect::new(50, 50, 50, 50)));
    }

    #[test]
    fn test_union_rects() {
        let a = Rect::new(0, 0, 100, 100);
        let b = Rect::new(50, 50, 100, 100);
        let result = union_rects(&a, &b);
        assert_eq!(result, Rect::new(0, 0, 150, 150));
    }

    #[test]
    fn test_point_in_rect() {
        let rect = Rect::new(0, 0, 100, 100);
        assert!(point_in_rect(&Point::new(50, 50), &rect));
        assert!(!point_in_rect(&Point::new(150, 150), &rect));
    }

    #[test]
    fn test_rect_center() {
        let rect = Rect::new(0, 0, 100, 100);
        let center = rect_center(&rect);
        assert_eq!(center, Point::new(50, 50));
    }

    #[test]
    fn test_scale_rect() {
        let rect = Rect::new(0, 0, 100, 100);
        let scaled = scale_rect(&rect, 2.0);
        assert_eq!(scaled, Rect::new(-50, -50, 200, 200));
    }

    #[test]
    fn test_get_direction() {
        let from = Point::new(0, 0);
        assert_eq!(get_direction(&from, &Point::new(10, 0)), Direction::Right);
        assert_eq!(get_direction(&from, &Point::new(-10, 0)), Direction::Left);
        assert_eq!(get_direction(&from, &Point::new(0, 10)), Direction::Down);
        assert_eq!(get_direction(&from, &Point::new(0, -10)), Direction::Up);
        assert_eq!(get_direction(&from, &Point::new(10, 10)), Direction::DownRight);
    }
}
use js_sys::Date;
use scene::{Marker, Scene};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const ARC_SEGMENTS: usize = 36;

pub fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

pub fn normal(lon: f32, lat: f32) -> [f32; 3] {
    [lon.sin() * lat.cos(), lat.sin(), lon.cos() * lat.cos()]
}

pub fn sun(date: &Date) -> [f32; 3] {
    let year = date.get_utc_full_year();
    let start = Date::utc(f64::from(year), 0.0);
    let end = Date::utc(f64::from(year + 1), 0.0);
    let day = ((date.get_time() - start) / 86_400_000.0).floor();
    let minutes = f64::from(date.get_utc_hours() * 60 + date.get_utc_minutes())
        + f64::from(date.get_utc_seconds()) / 60.0;
    let gamma = std::f64::consts::TAU * (day + (minutes / 60.0 - 12.0) / 24.0)
        / ((end - start) / 86_400_000.0);
    let (s1, c1) = gamma.sin_cos();
    let (s2, c2) = (2.0 * gamma).sin_cos();
    let (s3, c3) = (3.0 * gamma).sin_cos();
    let equation = 229.18 * (0.000075 + 0.001868 * c1 - 0.032077 * s1 - 0.014615 * c2 - 0.040849 * s2);
    let latitude = 0.006918 - 0.399912 * c1 + 0.070257 * s1 - 0.006758 * c2
        + 0.000907 * s2 - 0.002697 * c3 + 0.00148 * s3;
    let longitude = ((720.0 - minutes - equation) / 4.0).to_radians();
    normal(longitude as f32, latitude as f32)
}

pub fn marker_position(marker: &Marker) -> [f32; 3] {
    [marker.longitude.to_radians(), marker.latitude.to_radians(), 1.012]
}

pub fn surface() -> Vec<f32> {
    let mut data = Vec::with_capacity(64 * 32 * 36);
    for row in 0..32 {
        let south = row as f32 * PI / 32.0 - FRAC_PI_2;
        let north = (row + 1) as f32 * PI / 32.0 - FRAC_PI_2;
        for column in 0..64 {
            let west = column as f32 * TAU / 64.0 - PI;
            let east = (column + 1) as f32 * TAU / 64.0 - PI;
            for (x, y) in [(west, south), (east, south), (east, north), (west, south), (east, north), (west, north)] {
                push(&mut data, [x, y, 1.0], [0.0; 3]);
            }
        }
    }
    data
}

fn push(data: &mut Vec<f32>, position: [f32; 3], color: [f32; 3]) {
    data.extend(position);
    data.extend(color);
}

pub fn markers(scene: &Scene) -> Vec<f32> {
    let mut data = Vec::with_capacity(scene.markers.len() * 6);
    for (index, marker) in scene.markers.iter().enumerate() {
        let color = if index == 0 {
            [1.0, 1.0, 1.0]
        } else if scene.routes.iter().any(|route| route.to == index && route.direct) {
            [1.0, 0.624, 0.263]
        } else {
            [0.475, 0.847, 1.0]
        };
        push(&mut data, marker_position(marker), color);
    }
    data
}

fn spherical_arc(start: [f32; 3], end: [f32; 3], t: f32) -> [f32; 3] {
    let first = normal(start[0], start[1]);
    let last = normal(end[0], end[1]);
    let dot = (0..3).map(|i| first[i] * last[i]).sum::<f32>().clamp(-1.0, 1.0);
    let angle = dot.acos();
    let projected: [f32; 3] = std::array::from_fn(|i| last[i] - first[i] * dot);
    let length = projected.iter().map(|i| i * i).sum::<f32>().sqrt();
    let direction = if length > 0.00001 {
        projected.map(|i| i / length)
    } else {
        let axis = if first[1].abs() < 0.8 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let projection = (0..3).map(|i| axis[i] * first[i]).sum::<f32>();
        let norm = (1.0 - projection * projection).sqrt();
        std::array::from_fn(|i| (axis[i] - first[i] * projection) / norm)
    };
    let (sin, cos) = (t * angle).sin_cos();
    let [x, y, z] = std::array::from_fn(|i| first[i] * cos + direction[i] * sin);
    [x.atan2(z), y.clamp(-1.0, 1.0).asin(), 1.013 + (PI * t).sin() * (0.075 + (angle * 0.095).min(0.22))]
}

fn flat_arc(start: [f32; 3], end: [f32; 3], t: f32) -> [f32; 3] {
    let dx = wrap(end[0] - start[0]);
    let dy = end[1] - start[1];
    let length = dx.hypot(dy);
    let bow = 2.0 * t * (1.0 - t) * (0.14 * length).min(0.45 * FRAC_PI_2);
    let flip = if dx < 0.0 { -1.0 } else { 1.0 };
    [
        start[0] + t * dx - flip * dy * bow / length.max(0.00001),
        start[1] + t * dy + flip * dx * bow / length.max(0.00001),
        1.013 + (PI * t).sin() * 0.02,
    ]
}

pub fn routes(scene: &Scene, flat: bool) -> Vec<f32> {
    let mut data = Vec::with_capacity(scene.routes.len() * ARC_SEGMENTS * 12);
    let arc = if flat { flat_arc } else { spherical_arc };
    for route in &scene.routes {
        let start = marker_position(&scene.markers[route.from]);
        let end = marker_position(&scene.markers[route.to]);
        let color = if route.direct { [1.0, 0.624, 0.263] } else { [0.25, 0.65, 0.90] };
        let mut previous = arc(start, end, 0.0);
        for index in 1..=ARC_SEGMENTS {
            let next = arc(start, end, index as f32 / ARC_SEGMENTS as f32);
            push(&mut data, previous, color);
            push(&mut data, next, color);
            previous = next;
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_routes_keep_endpoints_and_take_short_seam_path() {
        let scene = Scene::sample();
        for flat in [false, true] {
            let vertices = routes(&scene, flat);
            assert_eq!(vertices.len(), scene.routes.len() * ARC_SEGMENTS * 12);
            for (route, line) in scene.routes.iter().zip(vertices.chunks_exact(ARC_SEGMENTS * 12)) {
                let from = marker_position(&scene.markers[route.from]);
                let to = marker_position(&scene.markers[route.to]);
                assert!(wrap(line[0] - from[0]).abs() < 0.00001);
                assert!(wrap(line[line.len() - 6] - to[0]).abs() < 0.00001);
                assert!((line[line.len() - 5] - to[1]).abs() < 0.00001);
                if flat {
                    assert!((line[0] - line[line.len() - 6]).abs() <= PI);
                }
            }
        }
    }
}

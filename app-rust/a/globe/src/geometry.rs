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
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let length = dx.hypot(dy);
    let bulge = (0.14 * length).min(0.45 * FRAC_PI_2);
    let flip = if dx < 0.0 { -1.0 } else { 1.0 };
    let normal_scale = if length == 0.0 { 0.0 } else { flip * bulge / length };
    let bow = 2.0 * t * (1.0 - t) * normal_scale;
    // The flat vertex shader maps this third coordinate to (1 - radius) / 2.
    let lift = 0.006 + (PI * t).sin() * 0.02;
    [
        start[0] + t * dx - dy * bow,
        start[1] + t * dy + dx * bow,
        1.0 + 2.0 * lift,
    ]
}

pub fn routes(scene: &Scene, plane_center: Option<f32>) -> Vec<f32> {
    let mut data = Vec::with_capacity(scene.routes.len() * ARC_SEGMENTS * 12);
    for route in &scene.routes {
        let mut start = marker_position(&scene.markers[route.from]);
        let mut end = marker_position(&scene.markers[route.to]);
        let arc = if let Some(center) = plane_center {
            start[0] = wrap(start[0] - center);
            end[0] = wrap(end[0] - center);
            flat_arc
        } else {
            spherical_arc
        };
        let sample = |t| {
            let mut point = arc(start, end, t);
            // Return to the world coordinates used by the shader and the repeating map.
            if let Some(center) = plane_center { point[0] += center; }
            point
        };
        let color = if route.direct { [1.0, 0.624, 0.263] } else { [0.25, 0.65, 0.90] };
        let mut previous = sample(0.0);
        for index in 1..=ARC_SEGMENTS {
            let next = sample(index as f32 / ARC_SEGMENTS as f32);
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
    fn sphere_fixture_routes_keep_endpoints() {
        let scene = Scene::sample();
        let vertices = routes(&scene, None);
        assert_eq!(vertices.len(), scene.routes.len() * ARC_SEGMENTS * 12);
        for (route, line) in scene.routes.iter().zip(vertices.chunks_exact(ARC_SEGMENTS * 12)) {
            let from = marker_position(&scene.markers[route.from]);
            let to = marker_position(&scene.markers[route.to]);
            assert!(wrap(line[0] - from[0]).abs() < 0.00001);
            assert!(wrap(line[line.len() - 6] - to[0]).abs() < 0.00001);
            assert!((line[line.len() - 5] - to[1]).abs() < 0.00001);
        }
    }

    #[test]
    fn plane_routes_fold_each_end_at_the_current_center() {
        let scene = Scene::decode(br##"{
          "route":"#/globe",
          "markers":[
            {"city":"Shanghai","latitude":31.23,"longitude":121.47,"connections":1},
            {"city":"San Francisco","latitude":37.77,"longitude":-122.42,"connections":1},
            {"city":"London","latitude":51.5,"longitude":-0.12,"connections":1},
            {"city":"West","latitude":5,"longitude":-179.9,"connections":1},
            {"city":"East","latitude":6,"longitude":179.9,"connections":1}
          ],
          "routes":[
            {"from":0,"to":1,"direct":false}, {"from":1,"to":2,"direct":false},
            {"from":3,"to":4,"direct":true}
          ]
        }"##).unwrap();
        // Local endpoint degrees from beta.14 toLocalSample and createPlaneArc.
        for (center, expected) in [
            (121.47_f32, [[0.0, 116.11], [116.11, -121.59], [58.63, 58.43]]),
            (30.0, [[91.47, -152.42], [-152.42, -30.12], [150.1, 149.9]]),
            (0.0, [[121.47, -122.42], [-122.42, -0.12], [-179.9, 179.9]]),
        ] {
            let center = center.to_radians();
            let vertices = routes(&scene, Some(center));
            assert_eq!(vertices.len(), scene.routes.len() * ARC_SEGMENTS * 12);
            for (line, [start, end]) in vertices.chunks_exact(ARC_SEGMENTS * 12).zip(expected) {
                assert!(((line[0] - center).to_degrees() - start).abs() < 0.0001);
                assert!(((line[line.len() - 6] - center).to_degrees() - end).abs() < 0.0001);
                assert!(((line[2] - 1.0) * 0.5 - 0.006).abs() < 0.000001);
                let middle = line[ARC_SEGMENTS / 2 * 12 + 2];
                assert!(((middle - 1.0) * 0.5 - 0.026).abs() < 0.000001);
            }
        }

        let center = 121.47_f32.to_radians();
        let vertices = routes(&scene, Some(center));
        let second_route = ARC_SEGMENTS * 12;
        // beta.14 createRouteArc samples 9 and 18 for San Francisco to London.
        for (index, [x, y]) in [(9, [0.63784254, 0.5964639]), (18, [-0.019765519, 0.6808222])] {
            let at = second_route + index * 12;
            assert!(((vertices[at] - center) / FRAC_PI_2 - x).abs() < 0.000001);
            assert!((vertices[at + 1] / FRAC_PI_2 - y).abs() < 0.000001);
        }
    }
}

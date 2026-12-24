use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub struct Scene {
    pub route: String,
    pub markers: Vec<Marker>,
    pub routes: Vec<Route>,
}

#[derive(Deserialize, Serialize)]
pub struct Marker {
    pub city: String,
    pub latitude: f32,
    pub longitude: f32,
    pub connections: u32,
}

#[derive(Deserialize, Serialize)]
pub struct Route {
    pub from: usize,
    pub to: usize,
    pub direct: bool,
}

impl Scene {
    pub fn sample() -> Self {
        let markers = [
            ("Shanghai", 31.23, 121.47, 36),
            ("Singapore", 1.35, 103.82, 12),
            ("Tokyo", 35.68, 139.65, 16),
            ("San Francisco", 37.77, -122.42, 5),
            ("Sydney", -33.87, 151.21, 3),
        ];
        Self {
            route: "#/globe".into(),
            markers: markers
                .into_iter()
                .map(|(city, latitude, longitude, connections)| Marker {
                    city: city.into(),
                    latitude,
                    longitude,
                    connections,
                })
                .collect(),
            routes: (1..markers.len())
                .map(|to| Route {
                    from: 0,
                    to,
                    direct: to == 1,
                })
                .collect(),
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let scene: Self = serde_json::from_slice(bytes).map_err(|_| "Invalid globe scene JSON")?;
        if scene.route != "#/globe"
            || scene.markers.iter().any(|marker| {
                !(-90.0..=90.0).contains(&marker.latitude)
                    || !(-180.0..=180.0).contains(&marker.longitude)
            })
            || scene.routes.iter().any(|route| {
                route.from >= scene.markers.len() || route.to >= scene.markers.len()
            })
        {
            return Err("Invalid globe route or coordinates");
        }
        Ok(scene)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossing_the_module_boundary_preserves_scene() {
        let bytes = Scene::sample().encode().unwrap();
        let scene = Scene::decode(&bytes).unwrap();
        assert_eq!(scene.encode().unwrap(), bytes);
        assert_eq!(scene.markers[3].city, "San Francisco");
        assert_eq!(scene.routes[2].to, 3);
    }
}

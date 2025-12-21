pub struct AppConfig {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub window_title: &'static str,
    pub max_distance_meters: f32, // 赤色になる最大距離
}

impl AppConfig {
    pub fn new() -> Self {
        Self {
            width: 1280,
            height: 720,
            fps: 30, 
            window_title: "Depth Data",
            max_distance_meters: 3.0, 
        }
    }
}

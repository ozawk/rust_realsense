pub struct AppConfig {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub window_title: &'static str,
    /// ヒートマップ表示において赤色（遠方）となる最大距離（メートル）
    pub max_distance_meters: f32,
}

impl AppConfig {
    /// デフォルト設定で初期化
    pub fn new() -> Self {
        Self {
            width: 1280,
            height: 720,
            fps: 30, 
            window_title: "RealSense Depth Visualizer",
            max_distance_meters: 3.0, 
        }
    }
}

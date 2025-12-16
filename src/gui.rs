use minifb::{Window, WindowOptions, Scale};

pub struct DepthWindow {
    window: Window,
    width: usize,
    height: usize,
    buffer: Vec<u32>,
}

impl DepthWindow {
    /// ウィンドウを作成し、初期化
    pub fn new(title: &str, width: u32, height: u32) -> Self {
        let mut window = Window::new(
            title,
            width as usize,
            height as usize,
            WindowOptions {
                scale: Scale::X1,
                ..WindowOptions::default()
            },
        )
        .expect("Unable to create window");

        // 更新レートを約60FPSに制限
        window.limit_update_rate(Some(std::time::Duration::from_micros(16600)));

        Self {
            window,
            width: width as usize,
            height: height as usize,
            buffer: vec![0; (width * height) as usize],
        }
    }

    pub fn is_open(&self) -> bool {
        self.window.is_open() && !self.window.is_key_down(minifb::Key::Escape)
    }

    /// depthデータを受け取り、ヒートマップとして描画更新を行います
    pub fn update(&mut self, depth_data: &[u16], depth_scale: f32, max_dist: f32) {
        // depthデータをピクセルごとに処理 これはシングルスレッド
        for (i, &depth_raw) in depth_data.iter().enumerate() {
            if i >= self.buffer.len() { break; }

            // データが無効（0）の場合は黒色で表示
            if depth_raw == 0 {
                self.buffer[i] = 0;
                continue;
            }

            // 実際の距離（メートル）を計算
            let dist = depth_raw as f32 * depth_scale;
            
            // 指定された最大距離に基づいて 0.0(近) 〜 1.0(遠) に正規化
            let ratio = (dist / max_dist).min(1.0);

            // ヒートマップ配色の計算: 青(近) -> 緑 -> 赤(遠)
            let (r, g, b) = if ratio < 0.5 {
                let t = ratio * 2.0;
                (0, (255.0 * t) as u32, (255.0 * (1.0 - t)) as u32)
            } else {
                let t = (ratio - 0.5) * 2.0;
                ((255.0 * t) as u32, (255.0 * (1.0 - t)) as u32, 0)
            };

            // minifbのバッファ形式 (00RRGGBB) にパック
            self.buffer[i] = (r << 16) | (g << 8) | b;
        }

        self.window
            .update_with_buffer(&self.buffer, self.width, self.height)
            .unwrap();
    }
}

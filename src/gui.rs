use minifb::{Window, WindowOptions, Scale};
use font8x8::{BASIC_FONTS, UnicodeFonts};
use std::process::Command;
use std::time::{Duration, Instant};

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

pub struct ColorWindow {
    window: Window,
    width: usize,
    height: usize,
    buffer: Vec<u32>,
}

impl ColorWindow {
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
        .expect("Unable to create color window");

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

    /// RGB8データを受け取り、描画更新を行います
    pub fn update(&mut self, rgb_data: &[u8]) {
        // RGB8 (3 bytes) -> ARGB (4 bytes u32)
        for (i, chunk) in rgb_data.chunks(3).enumerate() {
            if i >= self.buffer.len() { break; }
            let r = chunk[0] as u32;
            let g = chunk[1] as u32;
            let b = chunk[2] as u32;
            
            self.buffer[i] = (r << 16) | (g << 8) | b;
        }

        self.window
            .update_with_buffer(&self.buffer, self.width, self.height)
            .unwrap();
    }
}

pub struct ImuWindow {
    window: Window,
    width: usize,
    height: usize,
    buffer: Vec<u32>,
}

impl ImuWindow {
    pub fn new(title: &str, width: u32, height: u32) -> Self {
        let mut window = Window::new(
            title,
            width as usize,
            height as usize,
            WindowOptions {
                scale: Scale::X2, // 文字が見やすいように2倍スケール
                ..WindowOptions::default()
            },
        )
        .expect("Unable to create IMU window");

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

    pub fn update(&mut self, accel: (f32, f32, f32), gyro: (f32, f32, f32)) {
        // バッファを黒でクリア
        for p in self.buffer.iter_mut() {
            *p = 0;
        }

        let text = format!(
            "IMU Data Stream\n\nAccel (m/s^2):\n  X: {:>8.3}\n  Y: {:>8.3}\n  Z: {:>8.3}\n\nGyro (rad/s):\n  X: {:>8.3}\n  Y: {:>8.3}\n  Z: {:>8.3}",
            accel.0, accel.1, accel.2, gyro.0, gyro.1, gyro.2
        );

        self.draw_text(10, 10, &text, 0x00FF00); // 緑色

        self.window
            .update_with_buffer(&self.buffer, self.width, self.height)
            .unwrap();
    }

    fn draw_text(&mut self, start_x: usize, start_y: usize, text: &str, color: u32) {
        let mut x = start_x;
        let mut y = start_y;

        for c in text.chars() {
            if c == '\n' {
                x = start_x;
                y += 10; // 行送り
                continue;
            }

            if let Some(glyph) = BASIC_FONTS.get(c) {
                for (row_idx, row) in glyph.iter().enumerate() {
                    for col_idx in 0..8 {
                        if (row & (1 << col_idx)) != 0 {
                            let px = x + col_idx;
                            let py = y + row_idx;
                            if px < self.width && py < self.height {
                                self.buffer[py * self.width + px] = color;
                            }
                        }
                    }
                }
            }
            x += 8;
        }
    }
}

pub struct SystemInfoWindow {
    window: Window,
    width: usize,
    height: usize,
    buffer: Vec<u32>,
    last_update: Instant,
    update_interval: Duration,
    battery_percentage: String,
    cpu_temp: String,
    battery_voltage: String,
    battery_charging_rate: String,
    battery_state: String,
    cmb1_voltage: String,
    cmb1_current: String,
}

impl SystemInfoWindow {
    pub fn new(title: &str, width: u32, height: u32) -> Self {
        let mut window = Window::new(
            title,
            width as usize,
            height as usize,
            WindowOptions {
                scale: Scale::X2, // 文字が見やすいように2倍スケール
                ..WindowOptions::default()
            },
        )
        .expect("Unable to create system info window");

        window.limit_update_rate(Some(std::time::Duration::from_micros(16600)));

        Self {
            window,
            width: width as usize,
            height: height as usize,
            buffer: vec![0; (width * height) as usize],
            last_update: Instant::now(),
            update_interval: Duration::from_secs(2), // 2秒ごとに更新
            battery_percentage: String::from("N/A"),
            cpu_temp: String::from("N/A"),
            battery_voltage: String::from("N/A"),
            battery_charging_rate: String::from("N/A"),
            battery_state: String::from("N/A"),
            cmb1_voltage: String::from("N/A"),
            cmb1_current: String::from("N/A"),
        }
    }

    pub fn is_open(&self) -> bool {
        self.window.is_open() && !self.window.is_key_down(minifb::Key::Escape)
    }

    fn get_battery_info() -> (String, String, String, String) {
        // upower -i /org/freedesktop/UPower/devices/battery_CMB1 でバッテリー情報を取得
        let output = Command::new("upower")
            .args(&["-i", "/org/freedesktop/UPower/devices/battery_CMB1"])
            .output();

        if let Ok(output) = output {
            let info = String::from_utf8_lossy(&output.stdout);
            
            let mut percentage = String::from("N/A");
            let mut voltage = String::from("N/A");
            let mut energy_rate = String::from("N/A");
            let mut state = String::from("N/A");

            for line in info.lines() {
                if line.contains("percentage:") {
                    if let Some(val) = line.split(':').nth(1) {
                        percentage = val.trim().to_string();
                    }
                } else if line.contains("voltage:") {
                    if let Some(val) = line.split(':').nth(1) {
                        voltage = val.trim().to_string();
                    }
                } else if line.contains("energy-rate:") {
                    if let Some(val) = line.split(':').nth(1) {
                        energy_rate = val.trim().to_string();
                    }
                } else if line.contains("state:") {
                    if let Some(val) = line.split(':').nth(1) {
                        state = val.trim().to_string();
                    }
                }
            }

            return (percentage, voltage, energy_rate, state);
        }

        (String::from("N/A"), String::from("N/A"), String::from("N/A"), String::from("N/A"))
    }

    fn get_sensor_info() -> String {
        // sensors コマンドでCPU温度を取得
        let output = Command::new("sensors")
            .output();

        if let Ok(output) = output {
            let info = String::from_utf8_lossy(&output.stdout);
            
            // coretemp-isa-0000 の Package id 0 を探す
            let mut in_coretemp = false;
            for line in info.lines() {
                if line.contains("coretemp-isa-0000") {
                    in_coretemp = true;
                    continue;
                }
                
                if in_coretemp {
                    if line.contains("Package id 0:") {
                        if let Some(temp_part) = line.split(':').nth(1) {
                            // "  +64.0°C  (high = ..." のような形式から温度を抽出
                            if let Some(temp) = temp_part.trim().split_whitespace().next() {
                                return temp.to_string();
                            }
                        }
                    }
                    
                    // 別のセンサーに移った場合
                    if line.contains("Adapter:") && !line.contains("ISA adapter") {
                        in_coretemp = false;
                    }
                }
            }
        }

        String::from("N/A")
    }

    fn get_cmb1_sensor_info() -> (String, String) {
        // sensors コマンドでCMB1-acpi-0から電圧と電流を取得
        let output = Command::new("sensors")
            .output();

        if let Ok(output) = output {
            let info = String::from_utf8_lossy(&output.stdout);
            
            let mut in_cmb1 = false;
            let mut voltage = String::from("N/A");
            let mut current = String::from("N/A");

            for line in info.lines() {
                if line.contains("CMB1-acpi-0") {
                    in_cmb1 = true;
                    continue;
                }
                
                if in_cmb1 {
                    if line.contains("in0:") {
                        // "in0:           7.57 V" のような形式から電圧を抽出
                        if let Some(parts) = line.split(':').nth(1) {
                            let trimmed = parts.trim();
                            if let Some(val) = trimmed.split_whitespace().next() {
                                voltage = format!("{} V", val);
                            }
                        }
                    } else if line.contains("curr1:") {
                        // "curr1:       456.00 mA" のような形式から電流を抽出
                        if let Some(parts) = line.split(':').nth(1) {
                            let trimmed = parts.trim();
                            // "456.00 mA" のような値を取得
                            let tokens: Vec<&str> = trimmed.split_whitespace().collect();
                            if tokens.len() >= 2 {
                                current = format!("{} {}", tokens[0], tokens[1]);
                            }
                        }
                    }
                    
                    // 次のアダプターセクションに移った場合
                    if line.contains("Adapter:") && !line.contains("ACPI interface") {
                        break;
                    }
                    
                    // 空行で次のセンサーに移った可能性
                    if line.is_empty() && voltage != "N/A" && current != "N/A" {
                        break;
                    }
                }
            }

            return (voltage, current);
        }

        (String::from("N/A"), String::from("N/A"))
    }

    pub fn update(&mut self) {
        // 一定間隔でシステム情報を更新
        if self.last_update.elapsed() >= self.update_interval {
            let (percentage, voltage, charging_rate, state) = Self::get_battery_info();
            self.battery_percentage = percentage;
            self.battery_voltage = voltage;
            self.battery_charging_rate = charging_rate;
            self.battery_state = state;
            self.cpu_temp = Self::get_sensor_info();
            
            let (cmb1_v, cmb1_c) = Self::get_cmb1_sensor_info();
            self.cmb1_voltage = cmb1_v;
            self.cmb1_current = cmb1_c;
            
            self.last_update = Instant::now();
        }

        // Charging Rate: 電流を計算 (I = P / V)
        let charging_rate_display = if self.battery_voltage != "N/A" && self.battery_charging_rate != "N/A" {
            // 電圧から数値を抽出 (例: "7.58 V" -> 7.58)
            let voltage_val = self.battery_voltage.split_whitespace().next()
                .and_then(|s| s.parse::<f64>().ok());
            
            // Charging Rateから数値を抽出 (例: "4.3416 W" -> 4.3416)
            let power_val = self.battery_charging_rate.split_whitespace().next()
                .and_then(|s| s.parse::<f64>().ok());
            
            if let (Some(v), Some(p)) = (voltage_val, power_val) {
                if v > 0.0 {
                    let current = p / v;
                    format!("{} ({:.3} A)", self.battery_charging_rate, current)
                } else {
                    self.battery_charging_rate.clone()
                }
            } else {
                self.battery_charging_rate.clone()
            }
        } else {
            self.battery_charging_rate.clone()
        };

        // Energy Rate: CMB1センサーの電圧と電流から計算
        let energy_rate_display = if self.cmb1_voltage != "N/A" && self.cmb1_current != "N/A" {
            // 電圧から数値を抽出 (例: "7.57 V" -> 7.57)
            let voltage_val = self.cmb1_voltage.split_whitespace().next()
                .and_then(|s| s.parse::<f64>().ok());
            
            // 電流から数値と単位を抽出 (例: "456.00 mA" -> 456.00, "mA")
            let current_parts: Vec<&str> = self.cmb1_current.split_whitespace().collect();
            let current_val = if current_parts.len() >= 2 {
                let val = current_parts[0].parse::<f64>().ok();
                let unit = current_parts[1];
                // mAの場合はAに変換
                if let Some(v) = val {
                    if unit == "mA" {
                        Some(v / 1000.0)
                    } else {
                        Some(v)
                    }
                } else {
                    None
                }
            } else {
                None
            };
            
            if let (Some(v), Some(c)) = (voltage_val, current_val) {
                let power = v * c;
                format!("{:.3} W ({}@{})", power, self.cmb1_current, self.cmb1_voltage)
            } else {
                format!("{}@{}", self.cmb1_current, self.cmb1_voltage)
            }
        } else {
            String::from("N/A")
        };

        // バッファを黒でクリア
        for p in self.buffer.iter_mut() {
            *p = 0;
        }

        let text = format!(
            "System Information\n\n=== Battery (CMB1) ===\nState:         {}\nPercentage:    {}\nVoltage:       {}\nCharging Rate: {}\nEnergy Rate:   {}\n\n=== CPU Temperature ===\nPackage id 0: {}",
            self.battery_state,
            self.battery_percentage,
            self.battery_voltage,
            charging_rate_display,
            energy_rate_display,
            self.cpu_temp
        );

        self.draw_text(10, 10, &text, 0x00FFFF); // シアン色

        self.window
            .update_with_buffer(&self.buffer, self.width, self.height)
            .unwrap();
    }

    fn draw_text(&mut self, start_x: usize, start_y: usize, text: &str, color: u32) {
        let mut x = start_x;
        let mut y = start_y;

        for c in text.chars() {
            if c == '\n' {
                x = start_x;
                y += 10; // 行送り
                continue;
            }

            if let Some(glyph) = BASIC_FONTS.get(c) {
                for (row_idx, row) in glyph.iter().enumerate() {
                    for col_idx in 0..8 {
                        if (row & (1 << col_idx)) != 0 {
                            let px = x + col_idx;
                            let py = y + row_idx;
                            if px < self.width && py < self.height {
                                self.buffer[py * self.width + px] = color;
                            }
                        }
                    }
                }
            }
            x += 8;
        }
    }
}


// use minifb::{Window, WindowOptions, Scale};

// pub struct DepthWindow {
//     window: Window,
//     width: usize,
//     height: usize,
//     buffer: Vec<u32>,
// }

// impl DepthWindow {
//     pub fn new(title: &str, width: u32, height: u32) -> Self {
//         let mut window = Window::new(
//             title,
//             width as usize,
//             height as usize,
//             WindowOptions {
//                 scale: Scale::X1,
//                 ..WindowOptions::default()
//             },
//         )
//         .expect("Unable to create window");

//         window.limit_update_rate(Some(std::time::Duration::from_micros(16600))); // ~60fps cap

//         Self {
//             window,
//             width: width as usize,
//             height: height as usize,
//             buffer: vec![0; (width * height) as usize],
//         }
//     }

//     pub fn is_open(&self) -> bool {
//         self.window.is_open() && !self.window.is_key_down(minifb::Key::Escape)
//     }

//     pub fn update(&mut self, depth_data: &[u16], depth_scale: f32, max_dist: f32) {
//         // 並列処理せずシンプルにループ（640x480なら十分高速）
//         for (i, &depth_raw) in depth_data.iter().enumerate() {
//             if i >= self.buffer.len() { break; }

//             if depth_raw == 0 {
//                 self.buffer[i] = 0; // 無効データは黒
//                 continue;
//             }

//             // 距離(m) = 生データ * スケール
//             let dist = depth_raw as f32 * depth_scale;
            
//             // 0.0(近) 〜 1.0(遠) に正規化
//             let ratio = (dist / max_dist).min(1.0);

//             // ヒートマップ計算: 青 -> 緑 -> 赤
//             let (r, g, b) = if ratio < 0.5 {
//                 let t = ratio * 2.0;
//                 (0, (255.0 * t) as u32, (255.0 * (1.0 - t)) as u32)
//             } else {
//                 let t = (ratio - 0.5) * 2.0;
//                 ((255.0 * t) as u32, (255.0 * (1.0 - t)) as u32, 0)
//             };

//             // minifb形式 (00RRGGBB)
//             self.buffer[i] = (r << 16) | (g << 8) | b;
//         }

//         self.window
//             .update_with_buffer(&self.buffer, self.width, self.height)
//             .unwrap();
//     }
// }

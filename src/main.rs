#![allow(non_upper_case_globals)]
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(improper_ctypes)]
#![allow(unused)]

include!(concat!(env!("OUT_DIR"), "/bindings.rs"));

// mod config;
mod gui;

use std::ptr;
use std::ffi::CStr;
use gui::{DepthWindow, ColorWindow, ImuWindow, SystemInfoWindow};

// フィルタ設定用の定数（わかりやすく定義）

// --- Decimation Filter (間引きフィルタ) 設定 ---
// 解像度を落としてノイズを低減し、処理負荷を下げます。
// 設定値 (Magnitude): 2〜8 の整数
// 2: 解像度 1/2 (面積比 1/4) -> 例: 1280x720 => 640x360
// 3: 解像度 1/3 (面積比 1/9)
// 4: 解像度 1/4 (面積比 1/16)
const DECIMATION_MAGNITUDE: f32 = 1.0; 

// --- 変換設定 ---
// 1: Depth -> Disparity (視差変換)
const TRANSFORM_DEPTH_TO_DISPARITY: u8 = 1;
// 0: Disparity -> Depth (深度変換)
const TRANSFORM_DISPARITY_TO_DEPTH: u8 = 0;

// キューの容量
const QUEUE_CAPACITY: i32 = 1;
// タイムアウト時間 (ms)
const TIMEOUT_MS: u32 = 5000;

pub struct AppConfig {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub window_title: &'static str,
    pub max_distance_meters: f32,
}

impl AppConfig {
    pub fn new() -> Self {
        Self {
            width: 1280,
            height: 720,
            fps: 30, 
            window_title: "Depth",
            max_distance_meters: 3.0, 
        }
    }
}


fn main() {
    let config = AppConfig::new();

    unsafe {
        let mut e: *mut rs2_error = ptr::null_mut();

        // 1. コンテキストの作成
        let ctx = rs2_create_context(RS2_API_VERSION as i32, &mut e);
        check_error(e);

        // 2. パイプラインの作成
        let pipeline = rs2_create_pipeline(ctx, &mut e);
        check_error(e);

        // 3. 設定の作成 (解像度とフレームレートを指定)
        let rs_config = rs2_create_config(&mut e);
        
        // Depthストリームの有効化
        rs2_config_enable_stream(
            rs_config,
            rs2_stream_RS2_STREAM_DEPTH,
            0,
            config.width as i32,
            config.height as i32,
            rs2_format_RS2_FORMAT_Z16,
            config.fps as i32,
            &mut e,
        );
        check_error(e);

        // Colorストリームの有効化 (RGB8)
        rs2_config_enable_stream(
            rs_config,
            rs2_stream_RS2_STREAM_COLOR,
            0,
            config.width as i32,
            config.height as i32,
            rs2_format_RS2_FORMAT_RGB8,
            config.fps as i32,
            &mut e,
        );
        check_error(e);

        // IMUストリームの有効化 (Accel & Gyro)
        // 解像度やFPSは0を指定してデフォルト設定を使用
        rs2_config_enable_stream(
            rs_config,
            rs2_stream_RS2_STREAM_ACCEL,
            0,
            0,
            0,
            rs2_format_RS2_FORMAT_MOTION_XYZ32F,
            0,
            &mut e,
        );
        check_error(e);

        rs2_config_enable_stream(
            rs_config,
            rs2_stream_RS2_STREAM_GYRO,
            0,
            0,
            0,
            rs2_format_RS2_FORMAT_MOTION_XYZ32F,
            0,
            &mut e,
        );
        check_error(e);

        // 4. パイプラインの開始
        println!("Starting RealSense Pipeline...");
        let pipeline_profile = rs2_pipeline_start_with_config(pipeline, rs_config, &mut e);
        check_error(e);

        // 5. デプススケールの取得
        let device = rs2_pipeline_profile_get_device(pipeline_profile, &mut e);
        let sensor_list = rs2_query_sensors(device, &mut e);
        let sensor = rs2_create_sensor(sensor_list, 0, &mut e);
        
        let depth_scale = rs2_get_option(
            sensor as *const rs2_options,
            rs2_option_RS2_OPTION_DEPTH_UNITS,
            &mut e
        );
        check_error(e);
        
        println!("Depth Scale: {:.6}", depth_scale);

        rs2_delete_sensor(sensor);
        rs2_delete_sensor_list(sensor_list);

        // --- フィルタの初期化 (リッチなデータ取得用) ---
        println!("Initializing Post-Processing Filters...");

        // A. Decimation Filter (間引きフィルタ)
        // 解像度を下げて(ダウンサンプリング)、ノイズを減らし、処理を軽くします。
        // Magnitude=2 の場合、縦横の解像度がそれぞれ1/2になります。
        let decimation_block = rs2_create_decimation_filter_block(&mut e);
        rs2_set_option(
            decimation_block as *const rs2_options,
            rs2_option_RS2_OPTION_FILTER_MAGNITUDE,
            DECIMATION_MAGNITUDE,
            &mut e
        );
        let decimation_queue = rs2_create_frame_queue(QUEUE_CAPACITY, &mut e);
        rs2_start_processing_queue(decimation_block, decimation_queue, &mut e);
        check_error(e);

        // B. Depth to Disparity (視差変換)
        // 深度(Depth: 距離m)を、視差(Disparity: ピクセルのズレ量)に変換します。
        // ステレオカメラの原理上、ノイズは視差に対して一様に乗りやすいため、
        // この変換を行ってから空間フィルタをかけると、より自然で高品質な結果が得られます。
        let depth_to_disparity_block = rs2_create_disparity_transform_block(TRANSFORM_DEPTH_TO_DISPARITY, &mut e);
        let depth_to_disparity_queue = rs2_create_frame_queue(QUEUE_CAPACITY, &mut e);
        rs2_start_processing_queue(depth_to_disparity_block, depth_to_disparity_queue, &mut e);
        check_error(e);

        // C. Spatial Filter (空間フィルタ)
        // 1フレーム内の情報を使って、エッジ(物体の輪郭)を保ちつつ、平滑化(スムージング)を行います。
        // ざらざらしたノイズを取り除くのに効果的です。
        let spatial_block = rs2_create_spatial_filter_block(&mut e);
        let spatial_queue = rs2_create_frame_queue(QUEUE_CAPACITY, &mut e);
        rs2_start_processing_queue(spatial_block, spatial_queue, &mut e);
        check_error(e);

        // D. Temporal Filter (時間フィルタ)
        // 過去のフレームの情報を使って、現在のフレームを安定させます。
        // 「dtで積分」というよりは、「過去のデータとの加重平均(指数移動平均)」を取るイメージです。
        // 静止している物体に対しては非常に強力にノイズを消しますが、
        // 素早く動く物体に対しては残像(ゴースト)が出ることがあります。
        let temporal_block = rs2_create_temporal_filter_block(&mut e);
        let temporal_queue = rs2_create_frame_queue(QUEUE_CAPACITY, &mut e);
        rs2_start_processing_queue(temporal_block, temporal_queue, &mut e);
        check_error(e);

        // E. Disparity to Depth (深度に戻す)
        // 視差空間でのフィルタ処理が終わったので、元の深度(メートル単位)に戻します。
        let disparity_to_depth_block = rs2_create_disparity_transform_block(TRANSFORM_DISPARITY_TO_DEPTH, &mut e);
        let disparity_to_depth_queue = rs2_create_frame_queue(QUEUE_CAPACITY, &mut e);
        rs2_start_processing_queue(disparity_to_depth_block, disparity_to_depth_queue, &mut e);
        check_error(e);

        // F. Hole Filling (穴埋め)
        // データの欠損(距離が測れなかった黒いピクセル)を、周囲のピクセル情報から推測して埋めます。
        let hole_filling_block = rs2_create_hole_filling_filter_block(&mut e);
        let hole_filling_queue = rs2_create_frame_queue(QUEUE_CAPACITY, &mut e);
        rs2_start_processing_queue(hole_filling_block, hole_filling_queue, &mut e);
        check_error(e);

        // 6. GUIウィンドウの初期化
        // Decimationによって解像度が変わるため、ウィンドウサイズもそれに合わせて計算します
        let window_width = (config.width as f32 / DECIMATION_MAGNITUDE) as usize;
        let window_height = (config.height as f32 / DECIMATION_MAGNITUDE) as usize;
        println!("Window Size: {}x{}", window_width, window_height);
        
        let mut depth_window = DepthWindow::new(config.window_title, window_width as u32, window_height as u32);
        let mut color_window = ColorWindow::new("RealSense Color Stream", config.width, config.height);
        let mut imu_window = ImuWindow::new("RealSense IMU Data", 400, 300);
        let mut system_info_window = SystemInfoWindow::new("System Information", 500, 300);

        // 7. メインループ
        while depth_window.is_open() && color_window.is_open() && imu_window.is_open() && system_info_window.is_open() {
            // システム情報ウィンドウの更新
            system_info_window.update();

            // フレームの待機
            let frames = rs2_pipeline_wait_for_frames(pipeline, TIMEOUT_MS, &mut e);
            
            if !e.is_null() {
                // フレーム取得エラー時はログを出力して継続
                let msg = get_error_msg(e);
                eprintln!("Frame Warning: {}", msg);
                rs2_free_error(e);
                e = ptr::null_mut();
                continue;
            }

            // フレームセット内のフレーム数を取得
            let num_frames = rs2_embedded_frames_count(frames, &mut e);
            
            let mut raw_depth_frame: *mut rs2_frame = ptr::null_mut();
            let mut color_frame: *mut rs2_frame = ptr::null_mut();
            let mut accel_frame: *mut rs2_frame = ptr::null_mut();
            let mut gyro_frame: *mut rs2_frame = ptr::null_mut();

            // フレームセットから各ストリームを探す
            for i in 0..num_frames {
                let frame = rs2_extract_frame(frames, i, &mut e);
                let profile = rs2_get_frame_stream_profile(frame, &mut e);
                
                let mut stream = rs2_stream_RS2_STREAM_ANY;
                let mut format = rs2_format_RS2_FORMAT_ANY;
                let mut index = 0;
                let mut unique_id = 0;
                let mut framerate = 0;
                
                rs2_get_stream_profile_data(profile, &mut stream, &mut format, &mut index, &mut unique_id, &mut framerate, &mut e);

                if stream == rs2_stream_RS2_STREAM_DEPTH {
                    raw_depth_frame = frame;
                } else if stream == rs2_stream_RS2_STREAM_COLOR {
                    color_frame = frame;
                } else if stream == rs2_stream_RS2_STREAM_ACCEL {
                    accel_frame = frame;
                } else if stream == rs2_stream_RS2_STREAM_GYRO {
                    gyro_frame = frame;
                } else {
                    rs2_release_frame(frame);
                }
            }

            // IMUデータの処理 (Accel & Gyro)
            if !accel_frame.is_null() && !gyro_frame.is_null() {
                let accel_data = rs2_get_frame_data(accel_frame, &mut e) as *const f32;
                let gyro_data = rs2_get_frame_data(gyro_frame, &mut e) as *const f32;
                
                // rs2_vector は float x, y, z なので、f32の配列としてアクセス可能
                let accel = std::slice::from_raw_parts(accel_data, 3);
                let gyro = std::slice::from_raw_parts(gyro_data, 3);

                imu_window.update(
                    (accel[0], accel[1], accel[2]),
                    (gyro[0], gyro[1], gyro[2])
                );

                rs2_release_frame(accel_frame);
                rs2_release_frame(gyro_frame);
            } else {
                // 片方だけ取れた場合も解放が必要
                if !accel_frame.is_null() { rs2_release_frame(accel_frame); }
                if !gyro_frame.is_null() { rs2_release_frame(gyro_frame); }
            }

            // Depthフレームの処理
            if !raw_depth_frame.is_null() {
                // --- フィルタパイプラインの実行 ---
                // 各フィルタはフレームの所有権を消費(consume)して、新しいフレームをキューに生成する

                // 1. Decimation (間引き)
                rs2_process_frame(decimation_block, raw_depth_frame, &mut e);
                let frame_decimated = rs2_wait_for_frame(decimation_queue, TIMEOUT_MS, &mut e);

                // 2. Depth -> Disparity
                rs2_process_frame(depth_to_disparity_block, frame_decimated, &mut e);
                let frame_disparity = rs2_wait_for_frame(depth_to_disparity_queue, TIMEOUT_MS, &mut e);

                // 3. Spatial Filter
                rs2_process_frame(spatial_block, frame_disparity, &mut e);
                let frame_spatial = rs2_wait_for_frame(spatial_queue, TIMEOUT_MS, &mut e);

                // 4. Temporal Filter
                rs2_process_frame(temporal_block, frame_spatial, &mut e);
                let frame_temporal = rs2_wait_for_frame(temporal_queue, TIMEOUT_MS, &mut e);

                // 5. Disparity -> Depth
                rs2_process_frame(disparity_to_depth_block, frame_temporal, &mut e);
                let frame_depth_restored = rs2_wait_for_frame(disparity_to_depth_queue, TIMEOUT_MS, &mut e);

                // 6. Hole Filling
                rs2_process_frame(hole_filling_block, frame_depth_restored, &mut e);
                let final_frame = rs2_wait_for_frame(hole_filling_queue, TIMEOUT_MS, &mut e);

                // --- データの取得と描画 ---
                // Decimationによりサイズが変わっている可能性があるため、フレームから直接サイズを取得
                let w = rs2_get_frame_width(final_frame, &mut e);
                let h = rs2_get_frame_height(final_frame, &mut e);
                let data_ptr = rs2_get_frame_data(final_frame, &mut e);
                
                let pixel_count = (w * h) as usize;
                
                // Rustのスライスとして安全に参照
                let depth_slice = std::slice::from_raw_parts(data_ptr as *const u16, pixel_count);

                // GUIの更新描画
                depth_window.update(depth_slice, depth_scale, config.max_distance_meters);

                // 最終フレームを解放
                rs2_release_frame(final_frame);
            }

            // Colorフレームの処理
            if !color_frame.is_null() {
                let data_ptr = rs2_get_frame_data(color_frame, &mut e);
                let w = rs2_get_frame_width(color_frame, &mut e);
                let h = rs2_get_frame_height(color_frame, &mut e);
                
                // RGB8なので 3 bytes/pixel
                let pixel_count = (w * h * 3) as usize;
                let rgb_slice = std::slice::from_raw_parts(data_ptr as *const u8, pixel_count);

                color_window.update(rgb_slice);

                rs2_release_frame(color_frame);
            }

            // 元のフレームセットを解放
            rs2_release_frame(frames);
        }

        // 終了処理とリソース解放
        rs2_delete_processing_block(decimation_block);
        rs2_delete_frame_queue(decimation_queue);
        rs2_delete_processing_block(depth_to_disparity_block);
        rs2_delete_frame_queue(depth_to_disparity_queue);
        rs2_delete_processing_block(spatial_block);
        rs2_delete_frame_queue(spatial_queue);
        rs2_delete_processing_block(temporal_block);
        rs2_delete_frame_queue(temporal_queue);
        rs2_delete_processing_block(disparity_to_depth_block);
        rs2_delete_frame_queue(disparity_to_depth_queue);
        rs2_delete_processing_block(hole_filling_block);
        rs2_delete_frame_queue(hole_filling_queue);

        rs2_pipeline_stop(pipeline, &mut e);
        rs2_delete_pipeline_profile(pipeline_profile);
        rs2_delete_config(rs_config);
        rs2_delete_pipeline(pipeline);
        rs2_delete_context(ctx);
    }
}

unsafe fn check_error(e: *mut rs2_error) {
    if !e.is_null() {
        panic!("RealSense Error: {}", get_error_msg(e));
    }
}

unsafe fn get_error_msg(e: *mut rs2_error) -> String {
    let msg_ptr = rs2_get_error_message(e);
    let func_ptr = rs2_get_failed_function(e);
    let msg = CStr::from_ptr(msg_ptr).to_string_lossy();
    let func = CStr::from_ptr(func_ptr).to_string_lossy();
    format!("{}: {}", func, msg)
}

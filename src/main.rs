#![allow(non_upper_case_globals)]
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(improper_ctypes)]
#![allow(unused)]

include!(concat!(env!("OUT_DIR"), "/bindings.rs"));

mod config;
mod gui;

use std::ptr;
use std::ffi::CStr;
use config::AppConfig;
use gui::DepthWindow;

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

        // 4. パイプラインの開始
        println!("Starting RealSense Pipeline...");
        let pipeline_profile = rs2_pipeline_start_with_config(pipeline, rs_config, &mut e);
        check_error(e);

        // 5. デプススケールの取得 0.0001とかのあれ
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

        // 6. GUIウィンドウの初期化
        let mut window = DepthWindow::new(config.window_title, config.width, config.height);

        // 7. メインループ
        while window.is_open() {
            // フレームの待機 (タイムアウト 5000ms)
            let frames = rs2_pipeline_wait_for_frames(pipeline, 5000, &mut e);
            
            if !e.is_null() {
                // フレーム取得エラー時はログを出力して継続
                let msg = get_error_msg(e);
                eprintln!("Frame Warning: {}", msg);
                rs2_free_error(e);
                e = ptr::null_mut();
                continue;
            }

            // デプスフレームの抽出
            let depth_frame = rs2_extract_frame(frames, 0, &mut e);
            
            // 生データへのポインタ取得
            let data_ptr = rs2_get_frame_data(depth_frame, &mut e);
            let pixel_count = (config.width * config.height) as usize;
            
            // Rustのスライスとして安全に参照
            let depth_slice = std::slice::from_raw_parts(data_ptr as *const u16, pixel_count);

            // GUIの更新描画
            window.update(depth_slice, depth_scale, config.max_distance_meters);

            // フレームリソースの解放
            rs2_release_frame(depth_frame);
            rs2_release_frame(frames);
        }

        // 終了処理とリソース解放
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

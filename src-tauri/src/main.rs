#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod capture;
mod commands;
mod scroll;
mod settings;
mod state;
mod stitch;
mod util;

use tauri::Manager;

fn main() {
    // 必须在创建任何窗口之前设置 DPI 感知，否则截图尺寸会与真实像素不一致
    util::init_process();

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let cfg = settings::load(&handle);
            app.manage(state::AppState::new(cfg));
            commands::register_shortcuts(&handle);

            if let Some(main) = app.get_webview_window("main") {
                let h = handle.clone();
                main.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { .. } = event {
                        h.exit(0);
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::prepare_capture,
            commands::start_capture,
            commands::overlay_confirm,
            commands::overlay_cancel,
            commands::capture_fullscreen,
            commands::close_window,
            commands::get_settings,
            commands::save_settings,
            commands::get_last_result,
            commands::copy_result,
            commands::reveal_result,
            commands::open_save_dir,
            commands::stop_scroll,
            commands::read_file_base64,
        ])
        .run(tauri::generate_context!())
        .expect("运行 SnapFlow 失败");
}

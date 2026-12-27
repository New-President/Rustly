pub fn settings_to_wire(model: &lively_models::SettingsModel) -> settings::SettingsDataModel {
    settings::SettingsDataModel {
        app_version: model.app_version.clone().unwrap_or_default(),
        language: model.language.clone().unwrap_or_default(),
        startup: model.startup,
        lively_zip_generate: model.lively_zip_generate,
        is_first_run: model.is_first_run,
        control_panel_opened: model.control_panel_opened,
        app_focus_pause: model.app_focus_pause.0,
        app_fullscreen_pause: model.app_fullscreen_pause.0,
        battery_pause: model.battery_pause.0,
        remote_desktop_pause: model.remote_desktop_pause.0,
        power_save_mode_pause: model.power_save_mode_pause.0,
        display_pause_settings: model.display_pause_settings.0,
        live_tile: model.live_tile,
        scaler_video: model.scaler_video.0,
        scaler_gif: model.scaler_gif.0,
        wallpaper_arrangement: model.wallpaper_arrangement.0,
        saved_url: model.saved_url.clone().unwrap_or_default(),
        process_timer_interval: model.process_timer_interval,
        wallpaper_wait_time: model.wallpaper_wait_time,
        safe_shutdown: model.safe_shutdown,
        is_restart: model.is_restart,
        input_forward: model.input_forward.0,
        mouse_input_mov_always: model.mouse_input_mov_always,
        tile_size: model.tile_size,
        video_player: model.video_player.0,
        video_player_hw_accel: model.video_player_hw_accel,
        gif_player: model.gif_player.0,
        web_browser: model.web_browser.0,
        gif_capture: model.gif_capture,
        multi_file_auto_import: model.multi_file_auto_import,
        selected_display: model.selected_display.as_ref().map(settings_display_to_wire),
        lively_gui_rendering: model.ui_mode.0,
        wallpaper_dir: model.wallpaper_dir.clone().unwrap_or_default(),
        wallpaper_dir_move_existing_wallpaper_new_dir: model
            .wallpaper_dir_move_existing_wallpaper_new_dir,
        sys_tray_icon: model.sys_tray_icon,
        auto_detect_online_streams: model.auto_detect_online_streams,
        extract_stream_meta_data: model.extract_stream_meta_data,
        web_debug_port: model.web_debug_port.clone().unwrap_or_default(),
        wallpaper_bundle_version: model.wallpaper_bundle_version,
        stream_quality: model.stream_quality.0,
        audio_volume_global: model.audio_volume_global,
        audio_only_on_desktop: model.audio_only_on_desktop,
        wallpaper_scaling: model.wallpaper_scaling.0,
        cef_disk_cache: model.cef_disk_cache,
        debug_menu: model.debug_menu,
        test_build: model.is_beta_opt_in,
        application_theme: model.application_theme.0,
        lock_screen_auto_wallpaper: model.lock_screen_auto_wallpaper,
        desktop_auto_wallpaper: model.desktop_auto_wallpaper,
        system_taskbar_theme: model.system_taskbar_theme.0,
        screensaver_idle_wait: idle_to_wire(model.screensaver_idle_delay.0),
        screensaver_oled_warning: model.screensaver_oled_warning,
        screensaver_empty_screen_show_black: model.screensaver_empty_screen_show_black,
        screensaver_lock_on_resume: model.screensaver_lock_on_resume,
        process_monitor_alogorithm: model.process_monitor_algorithm.0,
        keep_awake_ui: model.keep_awake_ui,
        picture_player: model.picture_player.0,
        remember_selected_screen: model.remember_selected_screen,
        updated: model.is_updated,
        application_theme_background: model.application_theme_background.0,
        application_theme_background_path: model
            .application_theme_background_path
            .clone()
            .unwrap_or_default(),
        theme_bundle_version: model.theme_bundle_version,
        app_previous_version: model.app_previous_version.clone().unwrap_or_default(),
        screensaver_arrangement: model.screensaver_arragement.0,
        screensaver_type: model.screensaver_type.0,
        updated_notify: model.is_updated_notify,
        screensaver_plugin_notify: model.is_screensaver_plugin_notify,
        screensaver_volume_global: model.screensaver_global_volume,
        screensaver_fade_in: model.screensaver_fade_in,
        video_target_color_space_mode: model.video_target_color_space_mode.0,
        display_audio_output: model.display_audio_output.0,
        selected_audio_output_display: model
            .selected_audio_output_display
            .as_ref()
            .map(settings_display_to_wire),
        visualizer_audio_device_id: model.visualizer_audio_device_id.clone().unwrap_or_default(),
        restart_after_lockscreen: model.is_restart_after_lockscreen,
    }
}

fn update_opt_string(slot: &mut Option<String>, wire: String) {
    if !wire.is_empty() || slot.is_some() {
        *slot = Some(wire);
    }
}

pub fn settings_from_wire(
    wire: settings::SettingsDataModel,
    model: &lively_models::SettingsModel,
) -> Result<lively_models::SettingsModel, Status> {
    let mut out = model.clone();
    update_opt_string(&mut out.app_version, wire.app_version);
    update_opt_string(&mut out.language, wire.language);
    out.startup = wire.startup;
    out.lively_zip_generate = wire.lively_zip_generate;
    out.is_first_run = wire.is_first_run;
    out.control_panel_opened = wire.control_panel_opened;
    out.app_focus_pause = lively_models::AppRules(wire.app_focus_pause);
    out.app_fullscreen_pause = lively_models::AppRules(wire.app_fullscreen_pause);
    out.battery_pause = lively_models::AppRules(wire.battery_pause);
    out.remote_desktop_pause = lively_models::AppRules(wire.remote_desktop_pause);
    out.power_save_mode_pause = lively_models::AppRules(wire.power_save_mode_pause);
    out.display_pause_settings = lively_models::DisplayPause(wire.display_pause_settings);
    out.live_tile = wire.live_tile;
    out.scaler_video = lively_models::WallpaperScaler(wire.scaler_video);
    out.scaler_gif = lively_models::WallpaperScaler(wire.scaler_gif);
    out.wallpaper_arrangement = lively_models::WallpaperArrangement(wire.wallpaper_arrangement);
    update_opt_string(&mut out.saved_url, wire.saved_url);
    out.process_timer_interval = wire.process_timer_interval;
    out.wallpaper_wait_time = wire.wallpaper_wait_time;
    out.safe_shutdown = wire.safe_shutdown;
    out.is_restart = wire.is_restart;
    out.input_forward = lively_models::InputForwardMode(wire.input_forward);
    out.mouse_input_mov_always = wire.mouse_input_mov_always;
    out.tile_size = wire.tile_size;
    out.video_player = lively_models::LivelyMediaPlayer(wire.video_player);
    out.video_player_hw_accel = wire.video_player_hw_accel;
    out.gif_player = lively_models::LivelyGifPlayer(wire.gif_player);
    out.web_browser = lively_models::LivelyWebBrowser(wire.web_browser);
    out.gif_capture = wire.gif_capture;
    out.multi_file_auto_import = wire.multi_file_auto_import;
    out.selected_display = wire.selected_display.map(settings_display_from_wire);
    out.ui_mode = lively_models::LivelyGUIState(wire.lively_gui_rendering);
    update_opt_string(&mut out.wallpaper_dir, wire.wallpaper_dir);
    out.wallpaper_dir_move_existing_wallpaper_new_dir =
        wire.wallpaper_dir_move_existing_wallpaper_new_dir;
    out.sys_tray_icon = wire.sys_tray_icon;
    out.auto_detect_online_streams = wire.auto_detect_online_streams;
    out.extract_stream_meta_data = wire.extract_stream_meta_data;
    update_opt_string(&mut out.web_debug_port, wire.web_debug_port);
    out.wallpaper_bundle_version = wire.wallpaper_bundle_version;
    out.stream_quality = lively_models::StreamQualitySuggestion(wire.stream_quality);
    out.audio_volume_global = wire.audio_volume_global;
    out.audio_only_on_desktop = wire.audio_only_on_desktop;
    out.wallpaper_scaling = lively_models::WallpaperScaler(wire.wallpaper_scaling);
    out.cef_disk_cache = wire.cef_disk_cache;
    out.debug_menu = wire.debug_menu;
    out.is_beta_opt_in = wire.test_build;
    out.application_theme = lively_models::AppTheme(wire.application_theme);
    out.lock_screen_auto_wallpaper = wire.lock_screen_auto_wallpaper;
    out.desktop_auto_wallpaper = wire.desktop_auto_wallpaper;
    out.system_taskbar_theme = lively_models::TaskbarTheme(wire.system_taskbar_theme);
    out.screensaver_idle_delay =
        lively_models::ScreensaverIdleTime(idle_from_wire(wire.screensaver_idle_wait)?);
    out.screensaver_oled_warning = wire.screensaver_oled_warning;
    out.screensaver_empty_screen_show_black = wire.screensaver_empty_screen_show_black;
    out.screensaver_lock_on_resume = wire.screensaver_lock_on_resume;
    out.process_monitor_algorithm =
        lively_models::ProcessMonitorAlgorithm(wire.process_monitor_alogorithm);
    out.keep_awake_ui = wire.keep_awake_ui;
    out.picture_player = lively_models::LivelyPicturePlayer(wire.picture_player);
    out.remember_selected_screen = wire.remember_selected_screen;
    out.is_updated = wire.updated;
    out.application_theme_background =
        lively_models::AppThemeBackground(wire.application_theme_background);
    update_opt_string(
        &mut out.application_theme_background_path,
        wire.application_theme_background_path,
    );
    out.theme_bundle_version = wire.theme_bundle_version;
    update_opt_string(&mut out.app_previous_version, wire.app_previous_version);
    out.screensaver_arragement =
        lively_models::WallpaperArrangement(wire.screensaver_arrangement);
    out.screensaver_type = lively_models::ScreensaverType(wire.screensaver_type);
    out.is_updated_notify = wire.updated_notify;
    out.is_screensaver_plugin_notify = wire.screensaver_plugin_notify;
    out.screensaver_global_volume = wire.screensaver_volume_global;
    out.screensaver_fade_in = wire.screensaver_fade_in;
    out.video_target_color_space_mode =
        lively_models::TargetColorspaceHintMode(wire.video_target_color_space_mode);
    out.display_audio_output = lively_models::DisplayAudioMode(wire.display_audio_output);
    out.selected_audio_output_display = wire
        .selected_audio_output_display
        .map(settings_display_from_wire);
    update_opt_string(
        &mut out.visualizer_audio_device_id,
        wire.visualizer_audio_device_id,
    );
    out.is_restart_after_lockscreen = wire.restart_after_lockscreen;
    Ok(out)
}

/**
 * 设置默认快照（与 yohu-protocol AppSettings::default 对齐）。
 * 运行时仍以 system.info 为准；本对象只作首屏兜底，由 testdata 契约锁死。
 */

import { LIBRARY_EXPAND_DEFAULT } from "./library-expand";
import { LOG_COLOR_SCHEME_DEFAULT } from "./log-color-scheme";
import { LOG_LINE_LAYOUT_DEFAULT } from "./log-line-layout";
import { USB_ENCODE } from "./mirror";
import type { AppSettings } from "./types";

export const APP_SETTINGS_DEFAULT: AppSettings = {
  adb_path: "",
  data_root: "",
  devices_auto_refresh: true,
  buffer_capacity: 100000,
  clear_device_on_start: false,
  theme: "system",
  density: "comfortable",
  export_default_path: "",
  export_ask_every_time: true,
  log_display_columns: {
    ts: true,
    uid: false,
    pid: true,
    tid: true,
    tag: true,
    app: true,
    level: true,
  },
  log_time_format: "datetime_millis",
  log_color_scheme: LOG_COLOR_SCHEME_DEFAULT,
  log_line_layout: LOG_LINE_LAYOUT_DEFAULT,
  mirror_max_size: USB_ENCODE.max_size,
  mirror_video_bit_rate: USB_ENCODE.video_bit_rate,
  mirror_max_fps: USB_ENCODE.max_fps,
  mirror_protocol: "usb",
  mirror_force_forward: false,
  mirror_openh264: true,
  mirror_right_click: "back",
  mirror_middle_click: "home",
  mirror_clipboard_sync: true,
  mirror_shortcuts: true,
  terminal_prepend_adb: false,
  files_drop_into_folder: false,
  files_paste_conflict: "rename",
  terminal_time_format: "time_millis",
  terminal_library_expand: {
    mode: LIBRARY_EXPAND_DEFAULT.mode,
    ids: [...LIBRARY_EXPAND_DEFAULT.ids],
  },
};

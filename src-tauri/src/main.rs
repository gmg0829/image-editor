// 去掉 Windows 生产环境下多余的终端窗口
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    image_editor_lib::run()
}

// 릴리스 빌드에서는 콘솔 창을 띄우지 않아요
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    onscene_lib::run()
}

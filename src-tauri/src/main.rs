#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some(taskbar_lib::GUARD_ARG) {
        if let Some(pid) = args.get(2).and_then(|pid| pid.parse().ok()) {
            taskbar_lib::guard(pid);
        }
        return;
    }
    taskbar_lib::run()
}

#![cfg_attr(not(test), windows_subsystem = "windows")]

mod birds;
mod data;
mod panel;
mod win;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let anchor = || Some((args.get(1)?.parse().ok()?, args.get(2)?.parse().ok()?));
    match args.first().map(String::as_str) {
        Some("--panel") => panel::run(panel::View::Main, None),
        Some("--huginn") => panel::run(panel::View::Huginn, anchor()),
        Some("--muninn") => panel::run(panel::View::Muninn, anchor()),
        other => {
            // Zaten çalışıyorsa yeni kuş açma, çalışan uygulamanın arayüzünü aç.
            if win::claim_single_instance() {
                birds::run(other != Some("--sessiz"));
            } else {
                win::tell_core(win::MSG_OPEN, 0);
            }
        }
    }
}

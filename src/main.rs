mod app;
mod audio;
mod command;

fn main() -> windows::core::Result<()> {
    app::run()
}

mod config;
mod preferences;
mod slide;
mod terminal;
mod workspace;
use gtk4::{Application, gio, glib, prelude::*};
use std::cell::OnceCell;

fn main() -> glib::ExitCode {
    let app = Application::builder()
        .application_id("io.github.serchrod.Dusk")
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let workspace = OnceCell::new();
    app.connect_command_line(move |app, cmd| {
        let args = cmd.arguments();
        let command = args.get(1).map_or(Some("show"), |s| s.to_str());
        if args.len() > 2
            || !matches!(
                command,
                Some(
                    "show"
                        | "hide"
                        | "toggle"
                        | "new-tab"
                        | "split-right"
                        | "split-down"
                        | "reload"
                )
            )
        {
            eprintln!("Usage: dusk [show|hide|toggle|new-tab|split-right|split-down|reload]");
            return glib::ExitCode::FAILURE;
        }
        if workspace.get().is_none() && matches!(command, Some("hide" | "reload")) {
            return glib::ExitCode::SUCCESS;
        }
        let first = workspace
            .get()
            .is_none_or(|ui: &std::rc::Rc<workspace::Workspace>| ui.is_empty());
        let ui = workspace.get_or_init(|| workspace::Workspace::new(app));
        let command = command.unwrap();
        if command == "reload" {
            ui.reload();
        } else if should_show(command, ui.slide.open.get()) {
            ui.show();
            if !first || command != "new-tab" {
                ui.action(command);
            }
        } else {
            ui.hide();
        }
        glib::ExitCode::SUCCESS
    });
    app.run()
}

fn should_show(action: &str, visible: bool) -> bool {
    match action {
        "hide" => false,
        "toggle" => !visible,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visibility_commands() {
        for visible in [false, true] {
            assert!(should_show("show", visible));
            assert!(!should_show("hide", visible));
            assert_eq!(should_show("toggle", visible), !visible);
        }
    }
}

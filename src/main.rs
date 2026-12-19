mod config;
mod slide;
use std::rc::Rc;

use gtk4::{Application, ApplicationWindow, gio, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use vte4::{Terminal, prelude::*};

fn main() -> glib::ExitCode {
    let app = Application::builder()
        .application_id("io.github.serchrod.Dusk")
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();

    let slide = Rc::new(slide::Slide::default());
    let css = std::cell::LazyCell::new(gtk4::CssProvider::new);
    // GTK forwards subsequent invocations to the running application.
    app.connect_command_line(move |app, cmd| {
        let args = cmd.arguments();
        let action = args.get(1).map_or(Some("show"), |a| a.to_str());
        if args.len() > 2 || !matches!(action, Some("show" | "hide" | "toggle")) {
            eprintln!("Usage: dusk [show|hide|toggle]");
            return glib::ExitCode::FAILURE;
        }
        let window = app.windows().into_iter().next();
        let visible = slide.open.get();
        if should_show(action.unwrap(), visible) {
            let first = window.is_none();
            let window = window.unwrap_or_else(|| create_window(app, &css, slide.clone()));
            if let Some(terminal) = window.child().and_downcast::<Terminal>() {
                let theme = match config::Theme::load() {
                    Ok(theme) => Some(theme),
                    Err(error) => {
                        eprintln!("Dusk: {error}");
                        first.then(config::Theme::bundled)
                    }
                };
                if let Some(theme) = theme {
                    slide.duration_ms.set(theme.animation_ms);
                    theme.apply(&window, &terminal, &css);
                }
            }
            slide.move_to(&window, true);
            if let Some(terminal) = window.child() {
                terminal.grab_focus();
            }
        } else if let Some(window) = window {
            slide.move_to(&window, false);
        }
        glib::ExitCode::SUCCESS
    });
    app.run()
}

fn should_show(action: &str, visible: bool) -> bool {
    action == "show" || (action == "toggle" && !visible)
}

fn create_window(
    app: &Application,
    css: &gtk4::CssProvider,
    slide: Rc<slide::Slide>,
) -> gtk4::Window {
    let terminal = Terminal::new();
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Dusk")
        .default_width(800)
        .css_classes(["dusk"])
        .child(&terminal)
        .build();

    gtk4::style_context_add_provider_for_display(
        &WidgetExt::display(&window),
        css,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    if std::env::var_os("DUSK_WINDOWED").is_none() && gtk4_layer_shell::is_supported() {
        window.init_layer_shell();
        window.set_layer(Layer::Overlay);
        // COSMIC drops focus if we switch to OnDemand after mapping.
        // Hiding unmaps the overlay and releases the keyboard.
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        window.set_decorated(false);

        // Some compositors deliver F12 to the focused overlay instead of the desktop.
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        keys.connect_key_pressed(move |keys, key, _, modifiers| {
            if key == gtk4::gdk::Key::F12
                && modifiers.is_empty()
                && let Some(window) = keys.widget().and_downcast::<gtk4::Window>()
            {
                slide.move_to(&window, !slide.open.get());
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(keys);
        for edge in [Edge::Top, Edge::Left, Edge::Right] {
            window.set_anchor(edge, true);
        }
    }

    let owner = window.downgrade();
    terminal.connect_child_exited(move |_, _| {
        if let Some(window) = owner.upgrade() {
            window.close();
        }
    });
    let shell = std::env::var("SHELL")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/bin/sh".into());
    let owner = window.downgrade();
    terminal.spawn_async(
        vte4::PtyFlags::DEFAULT,
        None,
        &[&shell],
        &[],
        glib::SpawnFlags::SEARCH_PATH,
        || {},
        -1,
        None::<&gio::Cancellable>,
        move |result| {
            if let Err(error) = result {
                eprintln!("Dusk could not start the shell: {error}");
                if let Some(window) = owner.upgrade() {
                    window.close();
                }
            }
        },
    );
    window.upcast()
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

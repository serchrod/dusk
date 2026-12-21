mod layout;
mod session;
use crate::config::LastExit;
use crate::{config::Theme, slide::Slide, terminal};
use gtk4::{
    self as gtk, Box as Row,
    Orientation::{Horizontal, Vertical},
    gdk, gio, glib,
    prelude::*,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::time::Instant;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};
use vte4::{Terminal, prelude::*};

fn running_old_binary() -> bool {
    use std::os::unix::{ffi::OsStrExt, fs::MetadataExt};
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Some(path) = exe.as_os_str().as_bytes().strip_suffix(b" (deleted)") else {
        return false;
    };
    let path = std::ffi::OsStr::from_bytes(path);
    let Ok(current) = std::fs::metadata("/proc/self/exe") else {
        return false;
    };
    std::fs::metadata(path)
        .is_ok_and(|installed| (current.dev(), current.ino()) != (installed.dev(), installed.ino()))
}

struct Tab {
    id: u32,
    page: Row,
    button: gtk::Button,
    header: Row,
    last: glib::WeakRef<Terminal>,
}

#[derive(Clone, Copy)]
enum CloseTarget {
    Pane,
    Tab(u32),
    Quit,
}

pub struct Workspace {
    session: session::Store,
    target: Cell<CloseTarget>,
    prompt: gtk::Label,
    accept: gtk::Button,
    window: gtk::Window,
    pub slide: Rc<Slide>,
    stack: gtk::Stack,
    strip: Row,
    tabs: RefCell<Vec<Tab>>,
    counter: Cell<u32>,
    last_restart: Cell<Option<Instant>>,
    theme: RefCell<Theme>,
    bindings: RefCell<Vec<(gdk::Key, gdk::ModifierType, String)>>,
    css: gtk::CssProvider,
    search: gtk::Entry,
    find_bar: Row,
    notice: gtk::Label,
    confirm: Row,
    menu: gtk::MenuButton,
    prefs: gtk::MenuButton,
    closing: glib::WeakRef<Terminal>,
    monitor: RefCell<Option<gio::FileMonitor>>,
}

fn button(icon: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::builder()
        .tooltip_text(tip)
        .focus_on_click(false)
        .build();
    if icon.starts_with("view-split") {
        let side = icon.contains("left");
        let glyph = gtk::DrawingArea::builder()
            .content_width(18)
            .content_height(18)
            .build();
        glyph.set_draw_func(move |area, ctx, w, h| {
            let c = area.color();
            ctx.set_source_rgba(c.red().into(), c.green().into(), c.blue().into(), 1.);
            ctx.translate((w as f64 - 16.) / 2., (h as f64 - 16.) / 2.);
            ctx.set_line_width(1.5);
            ctx.rectangle(1., 2., 14., 12.);
            if side {
                ctx.move_to(8., 2.);
                ctx.line_to(8., 14.);
            } else {
                ctx.move_to(1., 8.);
                ctx.line_to(15., 8.);
            }
            let _ = ctx.stroke();
        });
        b.set_child(Some(&glyph));
    } else {
        b.set_icon_name(icon);
    }
    b
}

fn terminals(w: &gtk::Widget) -> Vec<Terminal> {
    if let Some(t) = w.downcast_ref::<Terminal>() {
        return vec![t.clone()];
    }
    let mut list = Vec::new();
    let mut next = w.first_child();
    while let Some(child) = next {
        next = child.next_sibling();
        list.extend(terminals(&child));
    }
    list
}

impl Workspace {
    pub fn new(app: &gtk::Application) -> Rc<Self> {
        let root = Row::new(Vertical, 0);
        root.add_css_class("frame");
        let window: gtk::Window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("Dusk")
            .default_width(940)
            .css_classes(["dusk"])
            .child(&root)
            .build()
            .upcast();
        if std::env::var_os("DUSK_WINDOWED").is_none() && gtk4_layer_shell::is_supported() {
            window.init_layer_shell();
            window.set_layer(Layer::Overlay);
            window.set_keyboard_mode(KeyboardMode::OnDemand);
            window.set_decorated(false);
            for edge in [Edge::Top, Edge::Left, Edge::Right] {
                window.set_anchor(edge, true);
            }
        }
        let bar = Row::new(Horizontal, 4);
        bar.add_css_class("bar");
        let brand = gtk::Label::new(Some("◒  DUSK"));
        brand.add_css_class("brand");
        bar.append(&brand);
        let strip = Row::new(Horizontal, 3);
        let scroll = gtk::ScrolledWindow::builder()
            .hexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Automatic)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .child(&strip)
            .css_classes(["tabs"])
            .build();
        bar.append(&scroll);
        let menu = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .tooltip_text("Sessions and settings")
            .build();
        let stack = gtk::Stack::builder()
            .vexpand(true)
            .hhomogeneous(false)
            .vhomogeneous(false)
            .build();
        let search = gtk::Entry::builder()
            .placeholder_text("Find in this pane")
            .hexpand(true)
            .build();
        let find_bar = Row::new(Horizontal, 4);
        find_bar.append(&search);
        let notice = gtk::Label::builder()
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .css_classes(["notice", "warn"])
            .visible(false)
            .build();
        let confirm = Row::new(Horizontal, 8);
        let prompt = gtk::Label::new(None);
        confirm.append(&prompt);
        let accept = gtk::Button::new();
        for row in [&find_bar, &confirm] {
            row.add_css_class("notice");
            row.set_visible(false);
        }
        root.append(&bar);
        root.append(&notice);
        let update = gtk::Label::builder()
            .label("Dusk was updated. Finish running jobs, choose Save and quit, then reopen Dusk.")
            .css_classes(["notice", "warn"])
            .wrap(true)
            .visible(false)
            .build();
        root.append(&update);
        // A package replacement keeps the old process alive, including when hidden.
        glib::timeout_add_seconds_local(
            2,
            glib::clone!(
                #[weak]
                update,
                #[upgrade_or]
                glib::ControlFlow::Break,
                move || {
                    if running_old_binary() {
                        update.set_visible(true);
                        return glib::ControlFlow::Break;
                    }
                    glib::ControlFlow::Continue
                }
            ),
        );
        root.append(&confirm);
        root.append(&find_bar);
        root.append(&stack);
        let css = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(
            &WidgetExt::display(&window),
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        let ui = Rc::new(Self {
            session: session::Store::default(),
            target: Cell::new(CloseTarget::Pane),
            prompt,
            accept,
            window,
            slide: Rc::default(),
            stack,
            strip,
            tabs: RefCell::default(),
            counter: Cell::new(0),
            last_restart: Cell::new(None),
            bindings: RefCell::default(),
            theme: RefCell::new(Theme::bundled()),
            css,
            search,
            find_bar,
            notice,
            confirm,
            prefs: gtk::MenuButton::builder()
                .icon_name("preferences-system-symbolic")
                .tooltip_text("Appearance")
                .build(),
            closing: glib::WeakRef::new(),
            menu,
            monitor: RefCell::default(),
        });
        for (icon, tip, action) in [
            ("list-add-symbolic", "New tab   Ctrl+Shift+T", "new-tab"),
            (
                "edit-copy-symbolic",
                "Duplicate tab in current directory   Ctrl+Shift+D",
                "duplicate-tab",
            ),
            (
                "view-split-left-right-symbolic",
                "Split right   Ctrl+Shift+E",
                "split-right",
            ),
            (
                "view-split-top-bottom-symbolic",
                "Split down   Ctrl+Shift+H",
                "split-down",
            ),
            ("edit-find-symbolic", "Find   Ctrl+Shift+F", "find"),
        ] {
            let b = button(icon, tip);
            ui.bind(&b, action);
            bar.append(&b);
        }
        // Track the selected pane even while another application owns keyboard focus.
        ui.window.connect_focus_widget_notify(glib::clone!(
            #[weak]
            ui,
            move |window| {
                if let Some(t) =
                    gtk::prelude::GtkWindowExt::focus(window).and_downcast::<Terminal>()
                    && let Some(tab) = ui.tabs.borrow().iter().find(|tab| t.is_ancestor(&tab.page))
                {
                    tab.last.set(Some(&t));
                }
            }
        ));
        let full = button("view-fullscreen-symbolic", "Toggle fullscreen   F11");
        ui.bind(&full, "fullscreen");
        bar.append(&full);
        bar.append(&ui.prefs);
        bar.append(&ui.menu);
        let hide = button("pan-up-symbolic", "Hide   F12");
        ui.bind(&hide, "hide");
        bar.append(&hide);
        for (icon, tip, action) in [
            ("go-up-symbolic", "Previous", "prev"),
            ("go-down-symbolic", "Next", "next"),
            ("window-close-symbolic", "Close search", "cancel"),
        ] {
            let b = button(icon, tip);
            ui.bind(&b, action);
            ui.find_bar.append(&b);
        }
        let cancel = gtk::Button::with_label("Cancel");
        ui.bind(&cancel, "cancel");
        ui.bind(&ui.accept, "close-now");
        ui.confirm.append(&cancel);
        ui.confirm.append(&ui.accept);
        ui.search.connect_activate(glib::clone!(
            #[weak]
            ui,
            move |_| ui.action("next")
        ));
        ui.search.connect_changed(|e| e.remove_css_class("error"));
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed(glib::clone!(
            #[weak]
            ui,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, k, _, mods| ui.key(k, mods)
        ));
        ui.window.add_controller(keys);
        ui.window.connect_close_request(glib::clone!(
            #[weak]
            ui,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_| {
                ui.hide();
                glib::Propagation::Stop
            }
        ));
        ui.watch();
        ui.reload();
        ui.restore();
        ui
    }

    fn bind(self: &Rc<Self>, b: &gtk::Button, action: &'static str) {
        b.connect_clicked(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            move |_| ui.action(action)
        ));
    }

    fn watch(self: &Rc<Self>) {
        let dir = glib::user_config_dir().join("dusk");
        if let Ok(m) = gio::File::for_path(dir)
            .monitor_directory(gio::FileMonitorFlags::NONE, None::<&gio::Cancellable>)
        {
            let pending = Rc::new(Cell::new(false));
            m.connect_changed(glib::clone!(
                #[weak(rename_to=ui)]
                self,
                move |_, file, _, _| {
                    if file
                        .basename()
                        .is_some_and(|p| p == std::path::Path::new("config.toml"))
                        && !pending.replace(true)
                    {
                        let pending = pending.clone();
                        glib::timeout_add_local_once(Duration::from_millis(140), move || {
                            pending.set(false);
                            ui.reload();
                        });
                    }
                }
            ));
            self.monitor.replace(Some(m));
        }
    }

    pub fn reload(self: &Rc<Self>) {
        match Theme::load() {
            Ok(theme) => 'apply: {
                let mut bindings = Vec::new();
                for (action, accel) in &theme.shortcuts {
                    if accel.is_empty() {
                        continue;
                    }
                    if let Some((key, mods)) = gtk::accelerator_parse(accel) {
                        bindings.push((key.to_lower(), mods, action.clone()));
                    } else {
                        self.message(&format!("Invalid shortcut {accel}"));
                        break 'apply;
                    }
                }
                self.bindings.replace(bindings);
                self.theme.replace(theme);
                self.notice.set_visible(false);
            }
            Err(e) => self.message(&e),
        }
        let theme = self.theme.borrow();
        self.slide.duration_ms.set(theme.animation_ms);
        theme.style(&self.window, &self.css);
        for tab in self.tabs.borrow().iter() {
            for t in terminals(tab.page.upcast_ref()) {
                theme.apply(&t);
            }
        }
        self.build_menu(&theme);
        self.prefs.set_popover(Some(&crate::preferences::panel(
            &theme,
            glib::clone!(
                #[weak(rename_to=ui)]
                self,
                move || ui.reload()
            ),
        )));
    }

    fn message(&self, text: &str) {
        self.notice.set_text(text);
        self.notice.set_tooltip_text(Some(text));
        self.notice.set_visible(true);
    }
    fn build_menu(self: &Rc<Self>, theme: &Theme) {
        let pop = gtk::Popover::new();
        let list = Row::new(Vertical, 2);
        list.add_css_class("menu");
        for (name, cmd) in &theme.profiles {
            let b = gtk::Button::with_label(&format!("Open · {name}"));
            let cmd = cmd.clone();
            b.connect_clicked(glib::clone!(
                #[weak(rename_to=ui)]
                self,
                move |_| {
                    ui.menu.popdown();
                    ui.new_tab(Some(cmd.clone()));
                }
            ));
            list.append(&b);
        }
        for (label, action) in [
            ("Duplicate Tab     Ctrl Shift D", "duplicate-tab"),
            ("Copy     Ctrl Shift C", "copy"),
            ("Paste     Ctrl Shift V", "paste"),
            ("Larger text     Ctrl +", "in"),
            ("Smaller text     Ctrl −", "out"),
            ("Reset zoom     Ctrl 0", "reset"),
            ("Next pane     Alt →", "pane"),
            ("Reload settings", "reload"),
            ("Close pane     Ctrl Shift W", "close"),
            ("Save and quit", "save-quit"),
        ] {
            let b = gtk::Button::with_label(label);
            self.bind(&b, action);
            list.append(&b);
        }
        pop.set_child(Some(&list));
        let version = env!("CARGO_PKG_VERSION");
        let build = match option_env!("DUSK_DEB_REVISION") {
            Some(revision) => format!("Dusk {version}-{revision}"),
            None => format!("Dusk {version}"),
        };
        let label = gtk::Label::new(Some(&build));
        label.add_css_class("dim-label");
        list.append(&label);
        self.menu.set_popover(Some(&pop));
    }
    fn active(&self) -> Option<Terminal> {
        let page = self.stack.visible_child()?;
        let tabs = self.tabs.borrow();
        let tab = tabs.iter().find(|t| t.page == page)?;
        tab.last
            .upgrade()
            .filter(|t| t.is_ancestor(&page))
            .or_else(|| terminals(&page).into_iter().next())
    }

    fn select(&self, page: &Row) {
        self.dismiss();
        if self.stack.visible_child().is_some() {
            self.checkpoint();
        }
        self.stack.set_visible_child(page);
        for t in self.tabs.borrow().iter() {
            if t.page == *page {
                t.header.add_css_class("active");
                t.button.remove_css_class("attention");
                let a = self
                    .strip
                    .parent()
                    .and_downcast::<gtk::Viewport>()
                    .and_then(|v| v.hadjustment());
                if let Some(a) = a
                    && let Some(x) = t.header.compute_bounds(&self.strip)
                {
                    a.clamp_page(x.x() as f64, (x.x() + x.width()) as f64);
                }
            } else {
                t.header.remove_css_class("active");
            }
        }
        self.focus();
    }
    fn focus(&self) {
        if let Some(t) = self.active() {
            t.grab_focus();
        }
    }
    pub fn is_empty(&self) -> bool {
        self.tabs.borrow().is_empty()
    }

    pub fn show(self: &Rc<Self>) {
        if !self.slide.open.get() {
            self.reload();
        }
        if self.is_empty() {
            self.new_tab(None);
        }
        self.slide.move_to(&self.window, true);
        self.focus();
    }
    pub fn hide(&self) {
        self.checkpoint();
        self.menu.popdown();
        self.prefs.popdown();
        self.dismiss();
        self.slide.move_to(&self.window, false);
    }
    fn dismiss(&self) {
        self.accept.remove_css_class("save");
        self.confirm.set_visible(false);
        self.find_bar.set_visible(false);
    }
    fn make_tab(self: &Rc<Self>) -> (Row, u32) {
        let n = self.counter.get() + 1;
        self.counter.set(n);
        let page = Row::new(Vertical, 0);
        let b = gtk::Button::with_label(&format!("{n:02}   Shell"));
        b.set_focus_on_click(false);
        b.add_css_class("tab-title");
        b.set_cursor_from_name(Some("grab"));
        b.set_tooltip_text(Some("Drag to reorder tabs"));
        self.enable_drag(&b, n);
        b.connect_clicked(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            #[weak]
            page,
            move |_| ui.select(&page)
        ));
        let header = Row::new(Horizontal, 0);
        header.add_css_class("tab");
        let x = button("window-close-symbolic", &format!("Close tab {n:02}"));
        x.set_cursor_from_name(Some("pointer"));
        x.add_css_class("close-tab");
        x.connect_clicked(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            #[weak]
            page,
            move |_| {
                ui.dismiss();
                let panes = terminals(page.upcast_ref());
                if let [t] = panes.as_slice()
                    && ui.session.shell_alone(t)
                {
                    ui.close_tab(n);
                    return;
                }
                let count = panes.len();
                ui.target.set(CloseTarget::Tab(n));
                let prompt = if count == 1 {
                    format!("Close tab {n:02}? This may stop a running job.")
                } else {
                    format!("Close tab {n:02} and all {count} panes?")
                };
                ui.prompt.set_text(&prompt);
                ui.accept.add_css_class("save");
                ui.accept.set_label("Close tab");
                ui.confirm.set_visible(true);
            }
        ));
        header.append(&b);
        header.append(&x);
        self.strip.append(&header);
        self.stack.add_child(&page);
        self.tabs.borrow_mut().push(Tab {
            id: n,
            page: page.clone(),
            button: b,
            header,
            last: glib::WeakRef::new(),
        });
        (page, n)
    }
    fn new_tab(self: &Rc<Self>, cmd: Option<Vec<String>>) {
        self.open_tab(cmd, None);
    }

    fn open_tab(self: &Rc<Self>, cmd: Option<Vec<String>>, cwd: Option<&str>) {
        let (page, n) = self.make_tab();
        let t = self.spawn(&page, cmd, n, cwd);
        page.append(&t);
        self.select(&page);
    }

    fn spawn(
        self: &Rc<Self>,
        page: &Row,
        cmd: Option<Vec<String>>,
        n: u32,
        cwd: Option<&str>,
    ) -> Terminal {
        let t = Terminal::new();
        self.session.track(&t, cwd);
        t.set_hexpand(true);
        t.set_vexpand(true);
        self.theme.borrow().apply(&t);
        terminal::links(&t);
        terminal::context_menu(&t);
        t.connect_window_title_changed(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            #[weak]
            page,
            move |t| {
                if let Some(title) = t.window_title()
                    && !title.is_empty()
                    && let Some(tab) = ui.tabs.borrow().iter().find(|tab| tab.page == page)
                {
                    let title: String =
                        title.chars().filter(|c| !c.is_control()).take(26).collect();
                    tab.button.set_label(&format!("{n:02}   {title}"));
                }
            }
        ));
        t.connect_bell(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            #[weak]
            page,
            move |_| {
                if let Some(tab) = ui.tabs.borrow().iter().find(|tab| tab.page == page) {
                    tab.button.add_css_class("attention");
                }
            }
        ));
        t.connect_child_exited(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            move |t, status| {
                // On logout the session manager can signal every shell before GTK exits.
                if status & 0x7f != 0 {
                    ui.session
                        .pause_until
                        .set(Some(std::time::Instant::now() + Duration::from_secs(5)));
                }
                if status & 0x7f == 0 {
                    ui.shell_exited(t);
                } else {
                    ui.remove(t);
                }
            }
        ));
        let cmd = cmd.unwrap_or_else(|| {
            vec![
                std::env::var("SHELL")
                    .ok()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "/bin/sh".into()),
            ]
        });
        let argv: Vec<_> = cmd.iter().map(String::as_str).collect();
        t.spawn_async(
            vte4::PtyFlags::DEFAULT,
            cwd,
            &argv,
            &[],
            glib::SpawnFlags::SEARCH_PATH,
            || {},
            -1,
            None::<&gio::Cancellable>,
            glib::clone!(
                #[weak(rename_to=ui)]
                self,
                #[weak]
                t,
                move |result| {
                    if let Ok(pid) = result {
                        ui.session.started(&t, pid);
                        ui.checkpoint();
                    } else if let Err(error) = result {
                        let msg = format!("Cannot start shell: {error}");
                        eprintln!("{msg}");
                        ui.message(&msg);
                        ui.remove(&t);
                    }
                }
            ),
        );
        t
    }

    fn replace(old: &gtk::Widget, new: &gtk::Widget) {
        if let Some(parent) = old.parent() {
            if let Some(box_) = parent.downcast_ref::<Row>() {
                box_.remove(old);
                box_.append(new);
            } else if let Some(p) = parent.downcast_ref::<gtk::Paned>() {
                if p.start_child().as_ref() == Some(old) {
                    p.set_start_child(Some(new));
                } else {
                    p.set_end_child(Some(new));
                }
            }
        }
    }

    fn split(self: &Rc<Self>, t: &Terminal, side: bool) {
        let Some(page) = self.stack.visible_child().and_downcast::<Row>() else {
            return;
        };
        let p = gtk::Paned::new(if side { Horizontal } else { Vertical });
        p.set_hexpand(true);
        p.set_vexpand(true);
        let size = if side { t.width() } else { t.height() };
        gtk::prelude::GtkWindowExt::set_focus(&self.window, None::<&gtk::Widget>);
        Self::replace(t.upcast_ref(), p.upcast_ref());
        p.set_start_child(Some(t));
        let id = self
            .tabs
            .borrow()
            .iter()
            .find(|tab| tab.page == page)
            .map_or(0, |tab| tab.id);
        let next = self.spawn(&page, None, id, None);
        p.set_end_child(Some(&next));
        if size > 0 {
            p.set_position(size / 2);
        }
        next.grab_focus();
    }

    fn shell_exited(self: &Rc<Self>, t: &Terminal) {
        // Only a terminal directly inside the sole tab can be the final shell.
        let last = {
            let tabs = self.tabs.borrow();
            tabs.len() == 1 && t.parent().as_ref() == Some(tabs[0].page.upcast_ref())
        };
        let policy = self.theme.borrow().on_last_exit;
        if !last || policy == LastExit::Quit {
            self.remove(t);
            return;
        }

        self.dismiss();
        self.detach_tab(0);
        self.counter.set(0);
        // A misconfigured login shell may exit as soon as it starts.
        if policy == LastExit::Restart
            && self
                .last_restart
                .get()
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(1))
        {
            self.last_restart.set(Some(Instant::now()));
            self.new_tab(None);
            self.checkpoint();
        } else {
            if policy == LastExit::Restart {
                self.message("Repeated shell exits. Automatic restart paused.");
            }
            self.hide();
        }
    }

    fn remove(&self, t: &Terminal) {
        let Some(parent) = t.parent() else { return };
        self.confirm.set_visible(false);
        if let Some(p) = parent.downcast_ref::<gtk::Paned>() {
            let other = if p.start_child().as_ref() == Some(t.upcast_ref()) {
                p.end_child()
            } else {
                p.start_child()
            };
            if let Some(other) = other {
                if self.active().as_ref() == Some(t) {
                    gtk::prelude::GtkWindowExt::set_focus(&self.window, None::<&gtk::Widget>);
                }
                p.set_start_child(None::<&gtk::Widget>);
                p.set_end_child(None::<&gtk::Widget>);
                Self::replace(&parent, &other);
            }
            self.focus();
        } else if let Some(i) = {
            let tabs = self.tabs.borrow();
            tabs.iter().position(|tab| tab.page == parent)
        } {
            self.drop_tab(i);
        }
        self.checkpoint();
    }
    fn close_tab(&self, id: u32) {
        let index = self.tabs.borrow().iter().position(|tab| tab.id == id);
        if let Some(index) = index {
            self.drop_tab(index);
        }
    }

    fn detach_tab(&self, i: usize) -> bool {
        let parent = self.tabs.borrow()[i].page.clone().upcast::<gtk::Widget>();
        let visible = self.stack.visible_child().as_ref() == Some(&parent);
        let tab = self.tabs.borrow_mut().remove(i);
        self.stack.remove(&parent);
        self.strip.remove(&tab.header);
        visible
    }

    fn drop_tab(&self, i: usize) {
        let visible = self.detach_tab(i);
        if self.tabs.borrow().is_empty() {
            self.window.destroy();
        } else if visible {
            let next = {
                let tabs = self.tabs.borrow();
                tabs[i.min(tabs.len() - 1)].page.clone()
            };
            self.select(&next);
        }
        self.checkpoint();
    }

    pub fn action(self: &Rc<Self>, a: &str) {
        if a == "show" || a == "toggle" {
            return;
        }
        self.menu.popdown();
        let Some(t) = self.active() else { return };
        match a {
            "new-tab" => self.new_tab(None),
            "duplicate-tab" => {
                let dir = self.session.current_directory(&t);
                if let Some(path) = dir.as_ref().and_then(|p| p.to_str()) {
                    self.open_tab(None, Some(path));
                } else {
                    self.message(
                        "Cannot duplicate tab. The current local directory is unavailable.",
                    );
                }
            }
            "split-down" | "split-right" => self.split(&t, a == "split-right"),
            "copy" => t.copy_clipboard_format(vte4::Format::Text),
            "paste" => t.paste_clipboard(),
            "in" | "out" | "reset" => t.set_font_scale(match a {
                "in" => (t.font_scale() + 0.1).min(3.),
                "out" => (t.font_scale() - 0.1).max(0.5),
                _ => 1.,
            }),
            "find" => {
                self.dismiss();
                self.find_bar.set_visible(true);
                self.search.grab_focus();
                self.search.select_region(0, -1);
            }
            "next" | "prev" => {
                if terminal::search(&t, &self.search.text(), a == "prev") {
                    self.search.remove_css_class("error");
                } else {
                    self.search.add_css_class("error");
                }
            }
            "cancel" => {
                self.dismiss();
                self.notice.set_visible(false);
                t.search_set_regex(None, 0);
                self.focus();
            }
            "close" => {
                self.dismiss();
                self.target.set(CloseTarget::Pane);
                self.prompt
                    .set_text("Close this pane and stop its running shell?");
                self.accept.set_label("Close pane");
                self.closing.set(Some(&t));
                self.confirm.set_visible(true);
            }
            "save-quit" => {
                self.dismiss();
                self.target.set(CloseTarget::Quit);
                self.prompt
                    .set_text("Save the layout and stop all shells? Running programs will end.");
                self.accept.set_label("Save and quit");
                self.confirm.set_visible(true);
            }
            "close-now" if self.confirm.is_visible() => {
                self.dismiss();
                match self.target.get() {
                    CloseTarget::Pane => {
                        if self.closing.upgrade().as_ref() == Some(&t) {
                            self.remove(&t);
                        }
                    }
                    CloseTarget::Tab(id) => self.close_tab(id),
                    CloseTarget::Quit => self.quit_saved(),
                }
            }
            "hide" => self.hide(),
            "reload" => self.reload(),
            "pane" | "back-pane" => {
                if let Some(page) = self.stack.visible_child() {
                    let panes = terminals(&page);
                    if let Some(i) = panes.iter().position(|p| *p == t) {
                        let j = step(i, panes.len(), a == "pane");
                        panes[j].grab_focus();
                    }
                }
            }
            "fullscreen" => self.toggle_fullscreen(),
            "move-tab-left" | "move-tab-right" => {
                let movement = self
                    .tabs
                    .borrow()
                    .iter()
                    .enumerate()
                    .find(|(_, tab)| t.is_ancestor(&tab.page))
                    .map(|(i, tab)| {
                        (
                            tab.id,
                            if a == "move-tab-left" {
                                i.saturating_sub(1)
                            } else {
                                i + 1
                            },
                        )
                    });
                if let Some((id, index)) = movement {
                    self.move_tab(id, index);
                }
            }
            "prev-tab" | "next-tab" => {
                let next = {
                    let tabs = self.tabs.borrow();
                    tabs.iter()
                        .position(|tab| t.is_ancestor(&tab.page))
                        .map(|i| tabs[step(i, tabs.len(), a == "next-tab")].page.clone())
                };
                if let Some(page) = next {
                    self.select(&page);
                }
            }
            _ => (),
        }
    }

    fn key(self: &Rc<Self>, k: gdk::Key, m: gdk::ModifierType) -> glib::Propagation {
        use gdk::{Key as K, ModifierType as M};
        let m = m & gtk::accelerator_get_default_mod_mask();
        let override_action = self
            .bindings
            .borrow()
            .iter()
            .find(|(key, mods, _)| *key == k.to_lower() && *mods == m)
            .map(|(_, _, a)| a.clone());
        if let Some(action) = override_action
            && k != K::F12
        {
            self.action(&action);
            return glib::Propagation::Stop;
        }
        if m.intersects(M::SUPER_MASK | M::META_MASK | M::HYPER_MASK) {
            return glib::Propagation::Proceed;
        }
        let ctrl = m.contains(M::CONTROL_MASK);
        let shift = m.contains(M::SHIFT_MASK);
        let alt = m.contains(M::ALT_MASK);
        let a = match (k.to_lower(), ctrl, shift, alt) {
            (K::F12, false, false, false) => {
                if self.slide.open.get() {
                    self.hide();
                } else {
                    self.show();
                }
                return glib::Propagation::Stop;
            }
            (K::Escape, _, _, _)
                if self.find_bar.is_visible()
                    || self.confirm.is_visible()
                    || self.notice.is_visible() =>
            {
                "cancel"
            }
            (K::Return, false, true, false) if self.find_bar.is_visible() => "prev",
            (K::Return, false, false, false) if self.confirm.is_visible() => "close-now",
            (K::d, true, true, false) => "duplicate-tab",
            (K::t, true, true, false) => "new-tab",
            (K::w, true, true, false) => "close",
            (K::e, true, true, false) => "split-right",
            (K::h, true, true, false) => "split-down",
            (K::c, true, true, false) => "copy",
            (K::v, true, true, false) => "paste",
            (K::f, true, true, false) => "find",
            (K::F11, false, false, false) => "fullscreen",
            (K::Page_Up, true, true, false) => "move-tab-left",
            (K::Page_Down, true, true, false) => "move-tab-right",
            (K::Page_Up, true, false, false) => "prev-tab",
            (K::Page_Down, true, false, false) => "next-tab",
            (K::plus | K::equal | K::KP_Add, true, _, false) => "in",
            (K::minus | K::KP_Subtract, true, _, false) => "out",
            (K::_0, true, false, false) => "reset",
            (K::Right, false, false, true) => "pane",
            (K::Left, false, false, true) => "back-pane",
            _ => return glib::Propagation::Proceed,
        };
        if self.theme.borrow().shortcuts.contains_key(a) {
            return glib::Propagation::Proceed;
        }
        self.action(a);
        glib::Propagation::Stop
    }
}

fn step(i: usize, count: usize, forward: bool) -> usize {
    if forward {
        (i + 1) % count
    } else {
        (i + count - 1) % count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wraps_tabs_and_panes() {
        assert_eq!(step(0, 3, false), 2);
        assert_eq!(step(2, 3, true), 0);
        assert_eq!(step(0, 1, false), 0);
    }

    #[test]
    #[ignore = "Run with a Wayland display and a disposable test shell"]
    fn workspace_lifecycle() {
        gtk::init().unwrap();
        let app = gtk::Application::builder()
            .application_id("io.github.serchrod.Dusk.Test")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        app.register(None::<&gio::Cancellable>).unwrap();
        let ui = Workspace::new(&app);
        let wait = || {
            let loop_ = glib::MainLoop::new(None, false);
            let handle = loop_.clone();
            glib::timeout_add_local_once(Duration::from_millis(330), move || handle.quit());
            loop_.run();
        };
        ui.show();
        wait();
        let first = ui.active().unwrap();
        assert_eq!(first.context_menu_model().unwrap().n_items(), 3);
        assert_eq!(
            ui.key(
                gdk::Key::T,
                gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK
            ),
            glib::Propagation::Stop
        );
        wait();
        assert_ne!(first, ui.active().unwrap());
        let second_tab = ui.active().unwrap();
        ui.action("move-tab-left");
        assert!(second_tab.is_ancestor(&ui.tabs.borrow()[0].page));
        assert_eq!(second_tab, ui.active().unwrap());
        ui.action("move-tab-right");
        assert!(second_tab.is_ancestor(&ui.tabs.borrow()[1].page));
        ui.action("fullscreen");
        wait();
        if ui.window.is_layer_window() {
            assert!(ui.window.is_anchor(Edge::Bottom));
        }
        ui.action("fullscreen");
        wait();
        if ui.window.is_layer_window() {
            assert!(!ui.window.is_anchor(Edge::Bottom));
        }
        ui.action("prev-tab");
        wait();
        assert_eq!(first, ui.active().unwrap());
        ui.action("split-right");
        wait();
        let second = ui.active().unwrap();
        assert_eq!(second.context_menu_model().unwrap().n_items(), 3);
        second.activate_action("pane.select-all", None).unwrap();
        assert!(second.has_selection());
        assert!(!first.has_selection());
        second.unselect_all();
        assert_ne!(first, second);
        ui.action("split-down");
        wait();
        let third = ui.active().unwrap();
        assert_ne!(second, third);
        assert_eq!(terminals(&ui.stack.visible_child().unwrap()).len(), 3);
        ui.action("in");
        assert!(third.font_scale() > 1.);
        ui.action("reset");
        ui.action("find");
        ui.search.set_text("Dusk");
        ui.action("next");
        wait();
        if let Ok(file) = std::env::var("DUSK_TEST_SNAPSHOT") {
            let paint = gtk::WidgetPaintable::new(Some(&ui.window));
            let snap = gtk::Snapshot::new();
            paint.snapshot(&snap, ui.window.width().into(), ui.window.height().into());
            let node = snap.to_node().unwrap();
            ui.window
                .renderer()
                .unwrap()
                .render_texture(&node, None)
                .save_to_png(file)
                .unwrap();
        }
        ui.action("cancel");
        ui.prefs.popup();
        wait();
        ui.prefs.popdown();
        ui.menu.popup();
        wait();
        ui.menu.popdown();
        third.grab_focus();
        ui.action("close");
        ui.action("close-now");
        wait();
        assert_eq!(terminals(&ui.stack.visible_child().unwrap()).len(), 2);
        ui.remove(&second);
        wait();
        assert_eq!(first, ui.active().unwrap());
        ui.hide();
        wait();
        ui.show();
        wait();
        assert_eq!(first, ui.active().unwrap());
        ui.remove(&first);
        wait();
        assert_eq!(ui.tabs.borrow().len(), 1);
        // Change directory inside the child so a cached launch path would be wrong.
        ui.new_tab(Some(vec![
            "/bin/sh".into(),
            "-c".into(),
            "cd /tmp && exec sleep 12".into(),
        ]));
        wait();
        let source = ui.active().unwrap();
        assert_eq!(
            ui.key(
                gdk::Key::D,
                gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK
            ),
            glib::Propagation::Stop
        );
        wait();
        let duplicate = ui.active().unwrap();
        assert_ne!(source, duplicate);
        assert_eq!(
            ui.session.current_directory(&duplicate).unwrap(),
            std::fs::canonicalize("/tmp").unwrap()
        );
        ui.remove(&duplicate);
        ui.action("prev-tab");
        ui.action("split-right");
        wait();
        ui.action("split-down");
        wait();
        ui.action("move-tab-right");
        ui.action("save-quit");
        ui.action("close-now");
        wait();
        let restored = Workspace::new(&app);
        restored.show();
        wait();
        assert_eq!(restored.tabs.borrow().len(), 2);
        let page = restored.stack.visible_child().unwrap();
        assert_eq!(terminals(&page).len(), 3);
        assert_eq!(page, restored.tabs.borrow()[1].page);
        let close = restored.tabs.borrow()[1]
            .header
            .last_child()
            .and_downcast::<gtk::Button>()
            .unwrap();
        // Hit-test at the center of the rendered control rather than
        // emitting a clicked signal directly on a presumed target.
        let click = |button: &gtk::Button| {
            let bounds = button.compute_bounds(&restored.window).unwrap();
            let hit = restored
                .window
                .pick(
                    (bounds.x() + bounds.width() / 2.) as f64,
                    (bounds.y() + bounds.height() / 2.) as f64,
                    gtk::PickFlags::DEFAULT,
                )
                .unwrap();
            let target = if hit.is::<gtk::Button>() {
                hit
            } else {
                hit.ancestor(gtk::Button::static_type()).unwrap()
            };
            assert_eq!(target, *button);
            assert!(target.activate());
            wait();
        };
        restored.action("next-tab");
        wait();
        let kept = restored.stack.visible_child().unwrap();
        click(&close);
        assert_eq!(restored.stack.visible_child().unwrap(), kept);
        assert!(restored.confirm.is_visible());
        restored.action("cancel");
        assert_eq!(restored.tabs.borrow().len(), 2);
        click(&close);
        click(&restored.accept);
        assert_eq!(restored.tabs.borrow().len(), 1);
        let last = restored.tabs.borrow()[0]
            .header
            .last_child()
            .and_downcast::<gtk::Button>()
            .unwrap();
        let idle = restored.session.shell_alone(&restored.active().unwrap());
        click(&last);
        assert_eq!(restored.confirm.is_visible(), !idle);
        if restored.confirm.is_visible() {
            click(&restored.accept);
        }
        assert!(restored.tabs.borrow().is_empty());
    }
}

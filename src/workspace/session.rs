//! Persist layout and local directories only. Never replay commands or profiles.
use super::*;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Session {
    version: u8,
    selected: usize,
    tabs: Vec<SavedTab>,
}
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct SavedTab {
    focused: usize,
    layout: Node,
}
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Node {
    Shell {
        cwd: Option<PathBuf>,
    },
    Split {
        side: bool,
        fraction: f64,
        first: Box<Node>,
        second: Box<Node>,
    },
}
impl Node {
    fn count(&self) -> usize {
        match self {
            Self::Shell { .. } => 1,
            Self::Split { first, second, .. } => first.count() + second.count(),
        }
    }
}

struct Child {
    terminal: glib::WeakRef<Terminal>,
    pid: Option<i32>,
    cwd: Option<PathBuf>,
}

impl Child {
    fn live_directory(&self) -> Option<PathBuf> {
        let pid = self.pid?;
        fs::read_link(format!("/proc/{pid}/cwd")).ok()
    }
}

#[derive(Default)]
pub(super) struct Store {
    children: RefCell<Vec<Child>>,
    positions: RefCell<Vec<(glib::WeakRef<gtk::Paned>, f64)>>,
    previous: RefCell<Option<Session>>,
    stopped: Cell<bool>,
    pub(super) pause_until: Cell<Option<std::time::Instant>>,
}

fn path() -> PathBuf {
    #[cfg(test)]
    {
        std::env::temp_dir()
            .join(format!("dusk-test-{}", std::process::id()))
            .join("session.toml")
    }
    #[cfg(not(test))]
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| glib::home_dir().join(".local/state"))
        .join("dusk/session.toml")
}

fn decode(data: &str) -> Result<Session, String> {
    let state: Session = toml::from_str(data).map_err(|e| e.to_string())?;
    if state.version != 1 || state.tabs.iter().map(|t| t.layout.count()).sum::<usize>() > 128 {
        return Err("unsupported session version or more than 128 panes".into());
    }
    Ok(state)
}

impl Store {
    pub(super) fn track(&self, t: &Terminal, cwd: Option<&str>) {
        self.children.borrow_mut().push(Child {
            terminal: t.downgrade(),
            pid: None,
            cwd: cwd.map(PathBuf::from),
        });
    }
    pub(super) fn started(&self, t: &Terminal, pid: glib::Pid) {
        if let Some(c) = self
            .children
            .borrow_mut()
            .iter_mut()
            .find(|c| c.terminal.upgrade().as_ref() == Some(t))
        {
            c.pid = Some(pid.0);
        }
    }
    pub(super) fn current_directory(&self, t: &Terminal) -> Option<PathBuf> {
        self.children
            .borrow()
            .iter()
            .find(|child| child.terminal.upgrade().as_ref() == Some(t))?
            .live_directory()
            .filter(|path| path.is_absolute() && path.is_dir())
    }

    // A profile may be an editor or SSH itself. Only skip confirmation
    // for the configured shell when Linux reports no child processes.
    pub(super) fn shell_alone(&self, t: &Terminal) -> bool {
        let Some(pid) = self
            .children
            .borrow()
            .iter()
            .find(|c| c.terminal.upgrade().as_ref() == Some(t))
            .and_then(|c| c.pid)
        else {
            return false;
        };
        let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into());
        let Ok(shell) = fs::canonicalize(shell) else {
            return false;
        };
        fs::read_link(format!("/proc/{pid}/exe")).is_ok_and(|exe| exe == shell)
            && fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"))
                .is_ok_and(|children| children.trim().is_empty())
    }

    fn capture(&self, w: &gtk::Widget) -> Option<Node> {
        if let Some(t) = w.downcast_ref::<Terminal>() {
            let mut children = self.children.borrow_mut();
            let child = children
                .iter_mut()
                .find(|c| c.terminal.upgrade().as_ref() == Some(t))?;
            if let Some(dir) = child.live_directory()
                && dir.to_str().is_some()
            {
                child.cwd = Some(dir);
            }
            return Some(Node::Shell {
                cwd: child.cwd.clone(),
            });
        }
        let p = w.downcast_ref::<gtk::Paned>()?;
        let side = p.orientation() == Horizontal;
        let size = if side { p.width() } else { p.height() };
        let mut positions = self.positions.borrow_mut();
        let fraction = if p.is_mapped() && size > 0 && p.position() > 0 {
            (p.position() as f64 / size as f64).clamp(0.01, 0.99)
        } else {
            positions
                .iter()
                .find(|(weak, _)| weak.upgrade().as_ref() == Some(p))
                .map_or(0.5, |(_, f)| *f)
        };
        positions.retain(|(weak, _)| weak.upgrade().is_some_and(|v| v != *p));
        positions.push((p.downgrade(), fraction));
        drop(positions);
        Some(Node::Split {
            side,
            fraction,
            first: Box::new(self.capture(&p.start_child()?)?),
            second: Box::new(self.capture(&p.end_child()?)?),
        })
    }

    fn save(&self, state: Session) -> Result<(), String> {
        if self.previous.borrow().as_ref() == Some(&state) {
            return Ok(());
        }
        let file = path();
        if state.tabs.is_empty() {
            if let Err(e) = fs::remove_file(file)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                return Err(e.to_string());
            }
        } else {
            let text = toml::to_string(&state).map_err(|e| e.to_string())?;
            fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
            gio::File::for_path(file)
                .replace_contents(
                    text.as_bytes(),
                    None,
                    false,
                    gio::FileCreateFlags::PRIVATE,
                    None::<&gio::Cancellable>,
                )
                .map_err(|e| e.to_string())?;
        }
        self.previous.replace(Some(state));
        Ok(())
    }
}

impl Workspace {
    pub(super) fn checkpoint(&self) -> bool {
        let store = &self.session;
        if store.stopped.get()
            || store
                .pause_until
                .get()
                .is_some_and(|until| std::time::Instant::now() < until)
        {
            return false;
        }
        store
            .children
            .borrow_mut()
            .retain(|c| c.terminal.upgrade().is_some());
        let tabs = self.tabs.borrow();
        let selected = tabs
            .iter()
            .position(|tab| self.stack.visible_child().as_ref() == Some(tab.page.upcast_ref()))
            .unwrap_or(0);
        let mut state = Session {
            version: 1,
            selected,
            tabs: vec![],
        };
        for tab in tabs.iter() {
            let Some(layout) = tab.page.first_child().and_then(|w| store.capture(&w)) else {
                return false;
            };
            let focused = terminals(tab.page.upcast_ref())
                .iter()
                .position(|t| tab.last.upgrade().as_ref() == Some(t))
                .unwrap_or(0);
            state.tabs.push(SavedTab { focused, layout });
        }
        if let Err(e) = store.save(state) {
            self.message(&format!("Could not save session: {e}"));
            return false;
        }
        true
    }

    fn rebuild(self: &Rc<Self>, page: &Row, id: u32, node: &Node) -> gtk::Widget {
        match node {
            Node::Shell { cwd } => {
                let dir = cwd.as_ref().map(|d| {
                    if d.is_absolute() && d.is_dir() {
                        d.clone()
                    } else {
                        glib::home_dir()
                    }
                });
                self.spawn(page, None, id, dir.as_ref().and_then(|d| d.to_str()))
                    .upcast()
            }
            Node::Split {
                side,
                fraction,
                first,
                second,
            } => {
                let p = gtk::Paned::new(if *side { Horizontal } else { Vertical });
                p.set_hexpand(true);
                p.set_vexpand(true);
                p.set_start_child(Some(&self.rebuild(page, id, first)));
                p.set_end_child(Some(&self.rebuild(page, id, second)));
                let fraction = if (0.0..1.0).contains(fraction) {
                    *fraction
                } else {
                    0.5
                };
                self.session
                    .positions
                    .borrow_mut()
                    .push((p.downgrade(), fraction));
                // Hidden tabs receive their first allocation only when selected.
                p.add_tick_callback(move |p, _| {
                    let size = if p.orientation() == Horizontal {
                        p.width()
                    } else {
                        p.height()
                    };
                    if size <= 0 {
                        return glib::ControlFlow::Continue;
                    }
                    p.set_position((size as f64 * fraction).round() as i32);
                    glib::ControlFlow::Break
                });
                p.upcast()
            }
        }
    }

    pub(super) fn restore(self: &Rc<Self>) {
        let loaded = match fs::read_to_string(path()) {
            Ok(txt) => decode(&txt).map(Some),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        };
        match loaded {
            Ok(Some(state)) if !state.tabs.is_empty() => {
                for tab in &state.tabs {
                    let (page, id) = self.make_tab();
                    let root = self.rebuild(&page, id, &tab.layout);
                    page.append(&root);
                    let active = terminals(&root);
                    self.tabs
                        .borrow()
                        .last()
                        .unwrap()
                        .last
                        .set(active.get(tab.focused));
                }
                let page = self.tabs.borrow()[state.selected.min(state.tabs.len() - 1)]
                    .page
                    .clone();
                self.select(&page);
                self.session.previous.replace(Some(state));
            }
            result => {
                if let Err(e) = result {
                    self.session.stopped.set(true);
                    self.message(&format!("Session file preserved. Autosave disabled: {e}"));
                }
                self.new_tab(None);
            }
        }
        glib::timeout_add_local(
            Duration::from_secs(1),
            glib::clone!(
                #[weak(rename_to=ui)]
                self,
                #[upgrade_or]
                glib::ControlFlow::Break,
                move || {
                    if ui.session.stopped.get() {
                        return glib::ControlFlow::Break;
                    }
                    ui.checkpoint();
                    glib::ControlFlow::Continue
                }
            ),
        );
    }
    pub(super) fn quit_saved(&self) {
        self.session.pause_until.set(None);
        if self.checkpoint() {
            self.session.stopped.set(true);
            self.window.destroy();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let leaf = || {
            Box::new(Node::Shell {
                cwd: Some("/home/test/Project A".into()),
            })
        };
        let state = Session {
            version: 1,
            selected: 0,
            tabs: vec![SavedTab {
                focused: 1,
                layout: Node::Split {
                    side: true,
                    fraction: 0.32,
                    first: leaf(),
                    second: leaf(),
                },
            }],
        };
        assert_eq!(decode(&toml::to_string(&state).unwrap()).unwrap(), state);
        assert!(decode("version=9\nselected=0\ntabs=[]").is_err());
    }
}

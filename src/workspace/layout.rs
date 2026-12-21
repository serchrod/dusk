use super::*;

impl Workspace {
    pub(super) fn toggle_fullscreen(&self) {
        let w = &self.window;
        if w.is_layer_window() {
            if !self.slide.open.get() {
                return;
            }
            self.slide.finish_open(w);
            let full = !w.is_anchor(Edge::Bottom);
            w.set_anchor(Edge::Bottom, full);
            w.set_exclusive_zone(if full { -1 } else { 0 });
            self.theme.borrow().style(w, &self.css);
        } else if w.is_fullscreen() {
            w.unfullscreen();
        } else {
            w.fullscreen();
        }
        self.focus();
    }

    pub(super) fn move_tab(&self, id: u32, index: usize) {
        let (header, previous, page) = {
            let mut tabs = self.tabs.borrow_mut();
            let Some(from) = tabs.iter().position(|tab| tab.id == id) else {
                return;
            };
            if index >= tabs.len() || index == from {
                return;
            }
            let tab = tabs.remove(from);
            tabs.insert(index, tab);
            (
                tabs[index].header.clone(),
                index.checked_sub(1).map(|i| tabs[i].header.clone()),
                tabs[index].page.clone(),
            )
        };
        self.strip.reorder_child_after(&header, previous.as_ref());
        self.select(&page);
        self.checkpoint();
    }

    pub(super) fn enable_drag(self: &Rc<Self>, button: &gtk::Button, id: u32) {
        let drag = gtk::GestureDrag::new();
        drag.set_button(1);
        drag.set_propagation_phase(gtk::PropagationPhase::Capture);
        let target = Rc::new(Cell::new(None));
        drag.connect_drag_update(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            #[strong]
            target,
            move |g, dx, _| {
                if dx.abs() < 6. && target.get().is_none() {
                    return;
                }
                let Some((start, _)) = g.start_point() else {
                    return;
                };
                let Some(bounds) = g.widget().and_then(|w| w.compute_bounds(&ui.strip)) else {
                    return;
                };
                g.set_state(gtk::EventSequenceState::Claimed);
                let x = bounds.x() + (start + dx) as f32;
                let tabs = ui.tabs.borrow();
                let index = tabs
                    .iter()
                    .position(|tab| {
                        tab.header
                            .compute_bounds(&ui.strip)
                            .is_some_and(|b| x < b.x() + b.width())
                    })
                    .unwrap_or(tabs.len().saturating_sub(1));
                target.set(Some(index));
                for (i, tab) in tabs.iter().enumerate() {
                    if i == index && tab.id != id {
                        tab.header.add_css_class("drop-target");
                    } else {
                        tab.header.remove_css_class("drop-target");
                    }
                }
            }
        ));
        drag.connect_drag_end(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            move |_, _, _| {
                for tab in ui.tabs.borrow().iter() {
                    tab.header.remove_css_class("drop-target");
                }
                if let Some(index) = target.take() {
                    ui.move_tab(id, index);
                }
            }
        ));
        button.add_controller(drag);
    }
}

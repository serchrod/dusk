use gtk4::{GestureClick, gdk, gio};
use vte4::{Regex, Terminal, prelude::*};

// PCRE2_UTF | NO_UTF_CHECK | NEVER_BACKSLASH_C (VTE defaults), MULTILINE and CASELESS.
const FLAGS: u32 = 0x40180000 | 0x400 | 0x08;

pub fn search(t: &Terminal, query: &str, backwards: bool) -> bool {
    if query.is_empty() {
        t.search_set_regex(None, 0);
        return true;
    }
    let literal = format!(r"\Q{}\E", query.replace(r"\E", r"\E\\E\Q"));
    if let Ok(regex) = Regex::for_search(&literal, FLAGS) {
        t.search_set_wrap_around(true);
        t.search_set_regex(Some(&regex), 0);
        if backwards {
            t.search_find_previous()
        } else {
            t.search_find_next()
        }
    } else {
        false
    }
}

pub fn links(t: &Terminal) {
    t.set_allow_hyperlink(true);
    if let Ok(regex) = Regex::for_match(r#"https?://[^\s<>"']*[^\s<>"'.,;:!?\])}]"#, FLAGS) {
        let tag = t.match_add_regex(&regex, 0);
        t.match_set_cursor_name(tag, "pointer");
    }
    let click = GestureClick::new();
    click.set_button(1);
    click.set_propagation_phase(gtk4::PropagationPhase::Capture);
    click.connect_pressed(|click, _, x, y| {
        if !click
            .current_event_state()
            .contains(gdk::ModifierType::CONTROL_MASK)
        {
            return;
        }
        if let Some(t) = click.widget().and_downcast::<Terminal>()
            && let Some(url) = t
                .check_hyperlink_at(x, y)
                .or_else(|| t.check_match_at(x, y).0)
            && web_link(&url)
        {
            click.set_state(gtk4::EventSequenceState::Claimed);
            gio::AppInfo::launch_default_for_uri_async(
                &url,
                None::<&gio::AppLaunchContext>,
                None::<&gio::Cancellable>,
                |result| {
                    if let Err(e) = result {
                        eprintln!("Cannot open URL: {e}");
                    }
                },
            );
        }
    });
    t.add_controller(click);
}

fn web_link(url: &str) -> bool {
    url.split_once("://").is_some_and(|(scheme, rest)| {
        !rest.is_empty()
            && (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_web_links() {
        assert!(web_link("https://example.org"));
        assert!(!web_link("file:///tmp/test"));
        assert!(!web_link("javascript:alert(1)"));
    }
}

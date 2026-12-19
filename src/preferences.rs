use crate::config::Theme;
use gtk4::{self as gtk, glib, prelude::*};
use std::fs;
use toml_edit::{DocumentMut, Value};

fn write_settings(values: &[(&str, Value)]) -> Result<(), String> {
    let dir = glib::user_config_dir().join("dusk");
    let path = dir.join("config.toml");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = gtk::gio::File::for_path(&path);
    let (source, tag) = match file.load_contents(None::<&gtk::gio::Cancellable>) {
        Ok((bytes, tag)) => (
            String::from_utf8(bytes.to_vec()).map_err(|e| e.to_string())?,
            tag,
        ),
        Err(e) if e.matches(gtk::gio::IOErrorEnum::NotFound) => (String::new(), None),
        Err(e) => return Err(e.to_string()),
    };
    let result = update(&source, values)?;
    file.replace_contents(
        result.as_bytes(),
        tag.as_deref(),
        false,
        gtk::gio::FileCreateFlags::PRIVATE,
        None::<&gtk::gio::Cancellable>,
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn update(source: &str, values: &[(&str, Value)]) -> Result<String, String> {
    let mut doc = source.parse::<DocumentMut>().map_err(|e| e.to_string())?;
    for (key, value) in values {
        let mut value = value.clone();
        if let Some(old) = doc.get(key).and_then(|i| i.as_value()) {
            *value.decor_mut() = old.decor().clone();
        }
        doc[key] = toml_edit::Item::Value(value);
    }
    let text = doc.to_string();
    Theme::parse(&text)?;
    Ok(text)
}

pub fn panel(theme: &Theme, saved: impl Fn() + 'static) -> gtk::Popover {
    let pop = gtk::Popover::new();
    let grid = gtk::Grid::builder()
        .row_spacing(8)
        .column_spacing(16)
        .build();
    let title = gtk::Label::new(Some("Appearance"));
    title.add_css_class("heading");
    grid.attach(&title, 0, 0, 2, 1);
    let choices = ["afterglow", "tide", "orchard"];
    let picker = gtk::DropDown::from_strings(&["Afterglow", "Tide", "Orchard"]);
    picker.set_selected(choices.iter().position(|s| *s == theme.theme).unwrap_or(0) as u32);
    let spin = |lo, hi, v| {
        let s = gtk::SpinButton::with_range(lo, hi, 1.);
        s.set_value(v);
        s
    };
    let size = spin(6., 72., theme.font_size.into());
    let opacity = spin(0., 100., (theme.opacity as f64 * 100.).round());
    let width = spin(25., 100., theme.width_percent.into());
    let height = spin(120., 8192., theme.height.into());
    let speed = spin(0., 2000., theme.animation_ms.into());
    let rows: [(&str, &gtk::Widget); 6] = [
        ("Theme", picker.upcast_ref()),
        ("Font · pt", size.upcast_ref()),
        ("Opacity · %", opacity.upcast_ref()),
        ("Width · %", width.upcast_ref()),
        ("Height · px", height.upcast_ref()),
        ("Slide · ms", speed.upcast_ref()),
    ];
    for (i, (label, widget)) in rows.iter().enumerate() {
        let l = gtk::Label::new(Some(label));
        l.set_xalign(0.);
        grid.attach(&l, 0, i as i32 + 1, 1, 1);
        grid.attach(*widget, 1, i as i32 + 1, 1, 1);
    }
    let error = gtk::Label::builder()
        .wrap(true)
        .max_width_chars(32)
        .visible(false)
        .build();
    grid.attach(&error, 0, 7, 2, 1);
    let save = gtk::Button::with_label("Save changes");
    save.add_css_class("save");
    grid.attach(&save, 0, 8, 2, 1);
    let original_height = theme.height;
    save.connect_clicked(glib::clone!(
        #[weak]
        pop,
        move |_| {
            let mut values = vec![
                ("theme", Value::from(choices[picker.selected() as usize])),
                ("font_size", Value::from(size.value_as_int() as i64)),
                ("opacity", Value::from(opacity.value() / 100.)),
                ("width_percent", Value::from(width.value_as_int() as i64)),
                ("animation_ms", Value::from(speed.value_as_int() as i64)),
            ];
            if height.value_as_int() != original_height {
                values.push(("height", Value::from(height.value_as_int() as i64)));
                values.push(("height_percent", Value::from(0i64)));
            }
            match write_settings(&values) {
                Ok(()) => {
                    pop.popdown();
                    saved();
                }
                Err(e) => {
                    error.set_text(&e);
                    error.set_visible(true);
                }
            }
        }
    ));
    pop.set_child(Some(&grid));
    pop
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_custom_settings() {
        let text = update(
            "height = 430 # note\n[profiles]\nBash=['bash']\n",
            &[("height", Value::from(480i64))],
        )
        .unwrap();
        assert!(text.contains("480 # note") && text.contains("Bash=['bash']"));
        assert!(update("invalid = [", &[]).is_err());
    }
}

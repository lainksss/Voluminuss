use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::PathBuf,
};
#[derive(Default)]
pub(super) struct Preferences {
    // Slots belong to an executable. Preserve live identities when the
    // Core Audio enumerator changes order or one sibling disappears.
    bindings: BTreeMap<String, BTreeMap<usize, audio::SessionIds>>,
    pub aliases: BTreeMap<String, String>,
    pub hidden: BTreeSet<String>,
    pub vertical: bool,
    pub position: Option<(i32, i32)>,
    pub size: Option<(i32, i32)>,
    pub dark: Option<bool>,
    pub hide_levels: bool,
    pub step: Option<u8>,
    pub grouped: bool,
    pub updates: crate::updates::Preferences,
    pub french: Option<bool>,
}
fn location() -> io::Result<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?;
    Ok(PathBuf::from(root).join("Voluminuss").join("panel.txt"))
}
impl Preferences {
    pub fn load() -> Self {
        let text = location().and_then(fs::read_to_string).unwrap_or_default();
        let mut prefs = Self::parse(&text);
        if !text
            .lines()
            .any(|l| matches!(l, "updates-off" | "updates-on"))
        {
            prefs.updates.disabled = super::settings::installer_disabled_updates();
        }
        prefs
    }
    fn parse(text: &str) -> Self {
        let mut bindings = BTreeMap::<String, BTreeMap<usize, audio::SessionIds>>::new();
        for line in text.lines().filter_map(|s| s.strip_prefix("binding ")) {
            let mut fields = line.split('\t');
            if let (Some(app), Some(slot), Some(logical), Some(instance), group) = (
                fields.next(),
                fields.next(),
                fields.next(),
                fields.next(),
                fields.next(),
            ) && let Ok(slot) = slot.parse::<u32>()
            {
                bindings.entry(app.into()).or_default().insert(
                    slot as usize,
                    audio::SessionIds {
                        group: group.unwrap_or_default().into(),
                        logical: logical.into(),
                        instance: instance.into(),
                    },
                );
            }
        }
        let field = |key: &str| text.lines().find_map(|s| s.strip_prefix(key));
        Self {
            updates: crate::updates::Preferences {
                disabled: text.lines().any(|s| s == "updates-off"),
                last_attempt: field("attempt ").and_then(|v| v.parse().ok()),
                last_success: field("success ").and_then(|v| v.parse().ok()),
                ignored: field("ignore ").map(String::from),
            },
            bindings,
            aliases: text
                .lines()
                .filter_map(|line| {
                    let (id, alias) = line.strip_prefix("alias ")?.split_once('\t')?;
                    (!id.is_empty() && !alias.is_empty()).then(|| (id.to_owned(), alias.to_owned()))
                })
                .collect(),
            position: text.lines().find_map(|line| {
                let (x, y) = line.strip_prefix("position ")?.split_once(' ')?;
                Some((x.parse().ok()?, y.parse().ok()?))
            }),
            size: text.lines().find_map(|line| {
                let (w, h) = line.strip_prefix("size ")?.split_once(' ')?;
                let (w, h) = (w.parse().ok()?, h.parse().ok()?);
                ((WIDTH..=32767).contains(&w) && (274..=32767).contains(&h)).then_some((w, h))
            }),
            dark: text.lines().find_map(|s| match s {
                "dark" => Some(true),
                "light" => Some(false),
                _ => None,
            }),
            hide_levels: text.lines().any(|s| s == "hide-levels"),
            grouped: text.lines().any(|s| s == "grouped"),
            step: text
                .lines()
                .find_map(|s| s.strip_prefix("step ")?.parse().ok())
                .filter(|n| matches!(n, 2 | 5 | 10)),
            french: text.lines().find_map(|s| match s {
                "fr" => Some(true),
                "en" => Some(false),
                _ => None,
            }),
            vertical: text.lines().any(|s| s == "vertical"),
            hidden: text
                .lines()
                .filter_map(|s| s.strip_prefix("hide "))
                .map(String::from)
                .collect(),
        }
    }
    pub fn save(&self) -> io::Result<()> {
        let file = location()?;
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?
        }
        let tmp = file.with_extension("tmp");
        fs::write(&tmp, self.encode())?;
        fs::rename(tmp, file)
    }
    fn encode(&self) -> String {
        let mut data = String::from(if self.vertical {
            "vertical\n"
        } else {
            "horizontal\n"
        });
        let u = &self.updates;
        if u.disabled {
            data.push_str("updates-off\n");
        } else {
            data.push_str("updates-on\n");
        }
        if let Some(time) = u.last_attempt {
            data.push_str(&format!("attempt {time}\n"));
        }
        if let Some(time) = u.last_success {
            data.push_str(&format!("success {time}\n"));
        }
        if let Some(tag) = &u.ignored {
            data.push_str(&format!("ignore {tag}\n"));
        }
        if let Some(dark) = self.dark {
            data.push_str(if dark { "dark\n" } else { "light\n" });
        }
        if self.hide_levels {
            data.push_str("hide-levels\n");
        }
        if self.grouped {
            data.push_str("grouped\n");
        }
        if let Some(step) = self.step {
            data.push_str(&format!("step {step}\n"));
        }
        if let Some(fr) = self.french {
            data.push_str(if fr { "fr\n" } else { "en\n" });
        }
        if let Some((w, h)) = self.size {
            data.push_str(&format!("size {w} {h}\n"));
        }
        if let Some((x, y)) = self.position {
            data.push_str(&format!("position {x} {y}\n"));
        }
        for (id, alias) in &self.aliases {
            data.push_str(&format!("alias {id}\t{alias}\n"));
        }
        for (app, slots) in &self.bindings {
            if !slots
                .keys()
                .any(|slot| self.aliases.contains_key(&slot_key(app, *slot)))
            {
                continue;
            }
            for (slot, ids) in slots {
                if [app, &ids.logical, &ids.instance]
                    .iter()
                    .all(|s| !s.chars().any(char::is_control))
                {
                    data.push_str(&format!(
                        "binding {app}\t{slot}\t{}\t{}\t{}\n",
                        ids.logical, ids.instance, ids.group
                    ));
                }
            }
        }
        for id in &self.hidden {
            if !id.contains(['\n', '\r']) {
                data.push_str(&format!("hide {id}\n"));
            }
        }
        data
    }
    pub fn rename(&mut self, id: String, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            self.aliases.remove(&id);
        } else if !id.is_empty() && !id.chars().chain(name.chars()).any(char::is_control) {
            self.aliases.insert(id, name.to_owned());
        }
    }
    pub fn session_keys(&mut self, channels: &[audio::Channel]) -> (Vec<String>, bool) {
        let mut keys = vec![String::new(); channels.len()];
        let mut groups = BTreeMap::<String, Vec<(usize, &audio::SessionIds)>>::new();
        for (index, ch) in channels.iter().enumerate() {
            if let Some(ids) = &ch.session {
                groups.entry(key(ch)).or_default().push((index, ids));
            } else {
                keys[index] = ch
                    .output_id
                    .as_deref()
                    .map(rename::output_key)
                    .unwrap_or_else(|| key(ch));
            }
        }
        let mut migrated = false;
        self.bindings.retain(|app, slots| {
            groups.contains_key(app)
                || slots
                    .keys()
                    .any(|slot| self.aliases.contains_key(&slot_key(app, *slot)))
        });
        for (app, rows) in groups {
            let ids: Vec<_> = rows.iter().map(|(_, ids)| *ids).collect();
            let named = self.bindings.get(&app).is_some_and(|slots| {
                slots
                    .keys()
                    .any(|n| self.aliases.contains_key(&slot_key(&app, *n)))
            });
            let before = named.then(|| self.bindings[&app].clone());
            let names = self.match_sessions(&app, &ids);
            if let Some(old) = before {
                migrated |= old != self.bindings[&app];
            }
            if let Some(old) = self.aliases.remove(&app) {
                self.aliases.entry(names[0].clone()).or_insert(old);
                migrated = true;
            }
            for ((index, _), id) in rows.into_iter().zip(names) {
                keys[index] = id;
            }
        }
        (keys, migrated)
    }

    fn match_sessions(&mut self, app: &str, ids: &[&audio::SessionIds]) -> Vec<String> {
        let slots = self.bindings.entry(app.into()).or_default();
        let mut assigned = vec![None; ids.len()];
        let mut used = BTreeSet::new();
        // A shared logical ID is insufficient when several sibling sessions
        // were recreated. Resolve only one-to-one matches in each pass.
        for pass in 0..3 {
            fn identity(id: &audio::SessionIds, pass: u8) -> &str {
                match pass {
                    0 => &id.instance,
                    1 => &id.group,
                    _ => &id.logical,
                }
            }

            for (i, id) in ids.iter().enumerate() {
                if assigned[i].is_some() {
                    continue;
                }
                let value = identity(id, pass);
                if value.is_empty()
                    || ids.iter().enumerate().any(|(j, other)| {
                        j != i && assigned[j].is_none() && identity(other, pass) == value
                    })
                {
                    continue;
                }
                let mut candidates = slots
                    .iter()
                    .filter(|(n, old)| !used.contains(*n) && identity(old, pass) == value);
                if let Some((&n, _)) = candidates.next()
                    && candidates.next().is_none()
                {
                    used.insert(n);
                    assigned[i] = Some(n);
                }
            }
        }
        let mut next = 0;
        let mut keys = Vec::with_capacity(ids.len());
        for (id, slot) in ids.iter().zip(assigned) {
            let n = slot.unwrap_or_else(|| {
                while used.contains(&next)
                    || ((slots.len() > 1 || ids.len() > 1)
                        && self.aliases.contains_key(&slot_key(app, next)))
                {
                    next += 1;
                }
                let n = next;
                next += 1;
                n
            });
            slots.insert(n, (*id).clone());
            keys.push(slot_key(app, n));
        }
        keys
    }
    pub fn sibling_names(&self, app: &str, current: &str) -> Vec<(String, String)> {
        self.bindings
            .get(app)
            .into_iter()
            .flat_map(|slots| slots.keys())
            .filter_map(|slot| {
                let key = slot_key(app, *slot);
                if key == current {
                    return None;
                }
                Some((key.clone(), self.aliases.get(&key)?.clone()))
            })
            .collect()
    }
    pub fn swap_names(&mut self, a: &str, b: &str) {
        let first = self.aliases.remove(a);
        if let Some(second) = self.aliases.remove(b) {
            self.aliases.insert(a.into(), second);
        }
        if let Some(first) = first {
            self.aliases.insert(b.into(), first);
        }
    }
    pub fn toggle(&mut self, key: String) {
        if !self.hidden.remove(&key) {
            self.hidden.insert(key);
        }
    }
}
fn slot_key(app: &str, slot: usize) -> String {
    format!("session:{slot}:{app}")
}
pub fn key(ch: &audio::Channel) -> String {
    if ch.path.is_empty() {
        ch.label.clone()
    } else {
        ch.path.to_lowercase()
    }
}
#[test]
fn restores_visibility_separately_from_orientation() {
    let mut p = Preferences::parse("vertical\nhide System sounds\n");
    assert!(p.hidden.contains("System sounds"));
    p.toggle("System sounds".into());
    assert!(p.hidden.is_empty() && p.vertical);
}

#[test]
fn size_is_optional_and_bounded() {
    assert_eq!(
        Preferences::parse("vertical\nsize 640 708").size,
        Some((640, 708))
    );
    for s in [
        "horizontal",
        "size 80 10",
        "size 100000 460",
        "size invalid",
    ] {
        assert_eq!(Preferences::parse(s).size, None);
    }
}

#[test]
fn signed_position_round_trips_with_existing_settings() {
    let mut p = Preferences::parse("vertical\nhide System sounds\nsize 615 590\nfr\n");
    assert_eq!(p.position, None);
    p.position = Some((-1840, -65));
    let restored = Preferences::parse(&p.encode());
    assert_eq!(restored.position, p.position);
    assert_eq!(restored.size, p.size);
    assert_eq!(restored.hidden, p.hidden);
    assert_eq!(restored.french, p.french);
    assert!(restored.vertical);
    assert_eq!(Preferences::parse("position 12 invalid").position, None);
}

#[test]
fn aliases_survive_restart_and_reset_without_affecting_visibility() {
    let mut p = Preferences::parse("hide app.exe\n");
    p.rename("app.exe".into(), "  Jeux & vidéo  ");
    p.rename("output:1".into(), "Casque 🎧");
    p.rename("output:2".into(), "Bureau");
    p.rename("output:3".into(), "a\nhide b");
    let mut restored = Preferences::parse(&p.encode());
    assert_eq!(restored.aliases.len(), 3);
    assert_eq!(restored.aliases["app.exe"], "Jeux & vidéo");
    assert_eq!(restored.aliases["output:1"], "Casque 🎧");
    restored.rename("output:1".into(), " ");
    assert!(!restored.aliases.contains_key("output:1"));
    assert_eq!(restored.aliases["output:2"], "Bureau");
    assert_eq!(restored.hidden, p.hidden);
}

#[test]
fn shared_logical_id_preserves_distinct_aliases_through_reordering() {
    let session = |id: &str| audio::SessionIds {
        group: String::new(),
        logical: "shared".into(),
        instance: id.into(),
    };
    let (a, b, c) = (session("a"), session("b"), session("c"));
    let mut p = Preferences::default();
    let app = "discord.exe";
    let keys = p.match_sessions(app, &[&a, &b]);
    assert_ne!(keys[0], keys[1]);
    p.rename(keys[0].clone(), "Call");
    p.rename(keys[1].clone(), "Notifications");
    let mut p = Preferences::parse(&p.encode());
    let reversed = p.match_sessions(app, &[&b, &a]);
    assert_eq!(p.aliases[&reversed[0]], "Notifications");
    assert_eq!(p.aliases[&reversed[1]], "Call");
    assert_eq!(p.match_sessions(app, &[&b]), [keys[1].clone()]);
    assert_eq!(p.match_sessions(app, &[&c, &b]), keys);
    p.rename(keys[1].clone(), "");
    assert_eq!(p.aliases[&keys[0]], "Call");
    assert!(!p.aliases.contains_key(&keys[1]));
}
#[test]
fn logical_ids_survive_new_instances_and_missing_ids_never_share_a_key() {
    let session = |id: &str| audio::SessionIds {
        group: String::new(),
        logical: id.into(),
        instance: String::new(),
    };
    let mut p = Preferences::default();
    let (a, b) = (session("voice"), session("music"));
    let first = p.match_sessions("app", &[&a, &b]);
    let second = p.match_sessions("app", &[&b, &a]);
    assert_eq!(second, [first[1].clone(), first[0].clone()]);
    let unknown = audio::SessionIds::default();
    let keys = p.match_sessions("other", &[&unknown, &unknown]);
    assert_ne!(keys[0], keys[1]);
}

#[test]
fn settings_round_trip_and_default_to_independent_controls() {
    let old = Preferences::parse("fr\nstep 255\n");
    assert!(!old.grouped && !old.hide_levels && old.dark.is_none() && old.step.is_none());
    let p = Preferences::parse("light\nstep 5\ngrouped\nhide-levels\nalias session:0:app\tCall\n");
    let restored = Preferences::parse(&p.encode());
    assert_eq!(restored.dark, Some(false));
    assert_eq!(restored.step, Some(5));
    assert!(restored.grouped && restored.hide_levels);
    assert_eq!(restored.aliases["session:0:app"], "Call");
}
#[test]
fn automatic_check_survives_restart() {
    let p = Preferences::parse("attempt 100\nsuccess 50\nignore v1.2.0\n");
    let u = Preferences::parse(&p.encode()).updates;
    assert!(!u.due(50) && !u.due(86499) && u.due(86500));
    assert_eq!(u.last_success, Some(50));
    assert!(!u.show("v1.2.0", false));
    assert!(!Preferences::parse("updates-off").updates.due(999999));
}
#[test]
fn recreated_groups_and_ambiguous_siblings_do_not_steal_names() {
    let make = |i: &str, g: &str| audio::SessionIds {
        instance: i.into(),
        logical: "shared".into(),
        group: g.into(),
    };
    let mut p = Preferences::default();
    let app = "chat";
    let keys = p.match_sessions(app, &[&make("a", "A"), &make("b", "B")]);
    p.rename(keys[0].clone(), "Call");
    p.rename(keys[1].clone(), "Notif");
    let mut p = Preferences::parse(&p.encode());
    let first = p.match_sessions(app, &[&make("new-b", "B")]);
    assert_eq!(first[0], keys[1]);
    let reversed = p.match_sessions(app, &[&make("new-b", "B"), &make("new-a", "A")]);
    assert_eq!(reversed, [keys[1].clone(), keys[0].clone()]);
    let unknown = p.match_sessions(app, &[&make("c", "C"), &make("d", "D")]);
    assert!(unknown.iter().all(|k| !p.aliases.contains_key(k)));
    p.swap_names(&unknown[0], &keys[0]);
    assert_eq!(p.aliases[&unknown[0]], "Call");
    assert_eq!(p.sibling_names(app, &unknown[0]).len(), 1);
}

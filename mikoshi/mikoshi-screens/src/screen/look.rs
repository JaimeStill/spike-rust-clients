//! The look: the theme each frame is drawn with, made from the settings and the sets, and what the sets tell.

use super::Screen;
use crate::Feed;
use mikoshi_state::command::Command as Asked;
use mikoshi_state::settings::{Offered, Scheme as Chosen, SetName, Settings};
use native_catalog::{Catalog, Event, Source as Whose, Wanted};
use native_components::Theme;
use native_components::tokens::{
    DEFAULT, DEFAULT_PALETTE, Families, Finding, Hue, Role as PaletteRole, Scheme,
};

/// The roles the client states over every palette: its accent is the palette's cyan, as the web client's app layer
/// sets `--color-accent: var(--cyan)` over web-foundation's magenta.
pub(super) const ROLES: &[(PaletteRole, Hue)] = &[(PaletteRole::Accent, Hue::Cyan)];

/// The shipped palettes in the order the web client's settings go through them.
const PALETTES: [&str; 4] = [DEFAULT_PALETTE, "github", "catppuccin", "everforest"];

/// The command that offers `offered`, which the catalog tells and no dialog covers.
pub(super) fn offer(offered: Offered) -> Asked {
    Asked::Settings(mikoshi_state::settings::Command::Offer(offered))
}

/// The command that tells what is wrong with the look, which no dialog covers.
pub(super) fn tell_of_look(told: Option<String>) -> Asked {
    Asked::Settings(mikoshi_state::settings::Command::TellOfLook(told))
}

/// Where a palette, a person's or the system's, fails the check, in each scheme, as the settings list it: first what
/// it adds to the set it extends, then what it keeps of that set's, under their own heading; `None` where it fails
/// nowhere, or the palette is shipped, whose sets are tested instead.
fn warnings(catalog: &Catalog, palette: &str) -> Option<String> {
    if catalog.get(palette)?.findings == 0 {
        return None;
    }
    let found = catalog.warnings(palette);
    let line = |(scheme, finding): &(Scheme, Finding)| {
        let scheme = match scheme {
            Scheme::Light => "Light",
            Scheme::Dark => "Dark",
        };
        let note = if finding.is_note() {
            " (a note: contrast wins)"
        } else {
            ""
        };
        format!("{scheme}: {finding}{note}.")
    };
    // The default's palette is zen's, which a person knows by that name.
    let laid_over = if found.baseline == DEFAULT {
        DEFAULT_PALETTE
    } else {
        &found.baseline
    };
    let baseline = laid_over;
    let added = found.added.len();
    let mut lines = vec![match added {
        0 => format!("{palette} adds no warnings to those of {baseline}."),
        _ => format!(
            "{palette} adds {added} warnings, where its colors fail the check. It is still used."
        ),
    }];
    if let Some(missing) = &found.missing {
        lines.push(format!(
            "It extends {missing}, which is missing, so {baseline} stands in for it."
        ));
    }
    lines.extend(found.added.iter().map(line));
    // What it keeps of its baseline's it didn't cause: a count, so that the list is what a person can mend.
    let kept = found.inherited.len();
    if kept > 0 {
        lines.push(format!(
            "It keeps {kept} warnings of {baseline}'s, not listed."
        ));
    }
    Some(lines.join("\n"))
}

/// What the settings want the screen to look like, with the system's scheme where they follow it.
pub(super) fn wanted(settings: &Settings, system: Scheme) -> Wanted {
    Wanted {
        palette: settings.palette.as_str().to_owned(),
        space: settings.space.as_str().to_owned(),
        letters: settings.letters.as_str().to_owned(),
        scheme: match settings.scheme {
            Chosen::System => system,
            Chosen::Light => Scheme::Light,
            Chosen::Dark => Scheme::Dark,
        },
        text: settings.text_size.pixels(),
    }
}

/// The sets each setting offers, as the catalog lists them: each by its name, and where it isn't
/// shipped, whose it is and what is wrong with it. A set that can't be read is offered as a
/// palette, so that choosing it says why.
pub(super) fn offered_sets(catalog: &Catalog) -> Offered {
    let mut offered = Offered::default();
    for set in catalog.list() {
        let mut said = Vec::new();
        match set.source {
            Whose::Shipped => {}
            Whose::System => said.push("the system's".to_owned()),
            Whose::Person => said.push("yours".to_owned()),
        }
        let is_refused = set.families == Families::NONE && !set.notices.is_empty();
        if is_refused {
            said.push("unreadable".to_owned());
        } else {
            // The warnings it adds to the set it extends, as its list and the look's notice count them: what it keeps
            // of that set's it didn't cause. What was wrong with reading it is apart.
            if set.added > 0 {
                said.push(format!("{} warnings", set.added));
            }
            match set.notices.len() {
                0 => {}
                1 => said.push("1 notice".to_owned()),
                count => said.push(format!("{count} notices")),
            }
        }
        let label = if said.is_empty() {
            set.name.clone()
        } else {
            format!("{} ({})", set.name, said.join(", "))
        };
        let entry = (SetName::new(set.name.clone()), label);
        // The default set is in each list under the name a person knows it by: its palette is the shipped zen, which
        // is offered in its place, once; its space is regular, and its type mono. It comes first there.
        let is_default = set.name == DEFAULT;
        if (set.families.palette || is_refused) && !is_default {
            offered.palettes.push(entry.clone());
        }
        if set.families.palette && set.findings > 0 {
            offered.warned.push(entry.0.clone());
        }
        for (has, list, usual) in [
            (set.families.space, &mut offered.spaces, "regular"),
            (set.families.letters, &mut offered.letters, "mono"),
        ] {
            if has && is_default {
                list.insert(0, (entry.0.clone(), usual.to_owned()));
            } else if has {
                list.push(entry.clone());
            }
        }
    }
    // The shipped palettes in the web client's order, and then a person's.
    let place = |(name, _): &(SetName, String)| {
        let mut known = PALETTES.iter();
        known
            .position(|it| *it == name.as_str())
            .unwrap_or(PALETTES.len())
    };
    offered.palettes.sort_by_key(place);
    offered
}

impl<F: Feed> Screen<F> {
    /// Reads the sets again, as when a file is added to a folder of them, and offers what is there now.
    pub(super) fn read_sets(&mut self) {
        self.themes.read_again();
        self.warnings = None;
        let _ = self.feed.run(offer(offered_sets(self.themes.catalog())));
    }

    /// Where the chosen palette fails the check, while the settings are open and the warnings are worked out.
    pub(super) fn warned(&self) -> Option<&str> {
        let palette = self.feed.state().settings().palette.as_str();
        let is_open = self.feed.state().dialog() == Some(&mikoshi_state::dialog::Dialog::Settings);
        match &self.warnings {
            Some((name, text)) if is_open && name == palette => text.as_deref(),
            _ => None,
        }
    }

    /// Makes the theme this frame is drawn with from the settings, and tells the state what the sets raised.
    pub(super) fn restyle(&mut self, width: f32) {
        let wanted = wanted(self.feed.state().settings(), self.system);
        self.themes.choose(&wanted);
        self.theme = Theme::new(&self.themes.resolved(&wanted), wanted.text, width);
        let is_open = self.feed.state().dialog() == Some(&mikoshi_state::dialog::Dialog::Settings);
        let is_known = self
            .warnings
            .as_ref()
            .is_some_and(|(name, _)| *name == wanted.palette);
        if is_open && !is_known {
            let text = warnings(self.themes.catalog(), &wanted.palette);
            self.warnings = Some((wanted.palette.clone(), text));
        }
        // The window tells the state each Event the sets raised: by this choice, or by reading them again.
        for Event::Told(told) in self.themes.events() {
            let _ = self.feed.run(tell_of_look(told));
        }
    }
}

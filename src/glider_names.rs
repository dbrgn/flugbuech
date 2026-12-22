//! Glider names.
//!
//! A glider is named "<manufacturer> <model> (<size>)", or "<manufacturer>
//! <model>" if the size is unknown. If several gliders of a user share that
//! name, e.g. because the same model was bought twice, each of them gets a
//! suffix to tell them apart: the serial number if known, otherwise the year
//! it was acquired, otherwise its ID. For example "Advance Xi (23, XI-1234)"
//! and "Advance Xi (23, 2024)". See [`glider_names`] for how remaining
//! collisions are resolved.

use std::collections::HashMap;

use jiff::civil;

use crate::models::{Glider, GliderWithStats};

/// The glider fields that make up its name.
pub struct GliderNameParts<'a> {
    pub id: i32,
    pub manufacturer: &'a str,
    pub model: &'a str,
    pub size: Option<&'a str>,
    pub serial_number: Option<&'a str>,
    pub since: Option<civil::Date>,
}

impl<'a> From<&'a Glider> for GliderNameParts<'a> {
    fn from(glider: &'a Glider) -> Self {
        Self {
            id: glider.id,
            manufacturer: &glider.manufacturer,
            model: &glider.model,
            size: glider.size.as_deref(),
            serial_number: glider.serial_number.as_deref(),
            since: glider.since,
        }
    }
}

impl<'a> From<&'a GliderWithStats> for GliderNameParts<'a> {
    fn from(glider: &'a GliderWithStats) -> Self {
        Self {
            id: glider.id,
            manufacturer: &glider.manufacturer,
            model: &glider.model,
            size: glider.size.as_deref(),
            serial_number: glider.serial_number.as_deref(),
            since: glider.since,
        }
    }
}

impl GliderNameParts<'_> {
    /// The name without a suffix to tell gliders apart.
    pub fn base_name(&self) -> String {
        format!("{} {}", self.manufacturer, self.model)
            + &self.size.map(|size| format!(" ({size})")).unwrap_or_default()
    }

    /// The name with the given suffix to tell gliders apart.
    fn name_with_suffix(&self, suffix: &str) -> String {
        match self.size {
            Some(size) => format!("{} {} ({size}, {suffix})", self.manufacturer, self.model),
            None => format!("{} {} ({suffix})", self.manufacturer, self.model),
        }
    }
}

/// How a glider name was formed, from most to least preferred.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum NameKind {
    /// Without a suffix
    Base,
    /// With the serial number or the year acquired
    Detail,
    /// With the glider ID, the last resort
    Id,
}

/// Name all gliders of a user, so that every name is unique. Returns a map
/// from glider ID to name.
///
/// Names can collide not only within gliders sharing a base name, but also
/// across them, e.g. "Advance Xi" with serial number "23" and "Advance Xi" in
/// size 23. Collisions are resolved over all names: If exactly one of the
/// colliding names is formed in the most preferred way, it is kept. The others
/// fall back to the ID, which they always yield to.
pub fn glider_names<'a>(gliders: impl IntoIterator<Item = GliderNameParts<'a>>) -> HashMap<i32, String> {
    let gliders: Vec<GliderNameParts> = gliders.into_iter().collect();
    let mut base_name_counts: HashMap<String, usize> = HashMap::new();
    for glider in &gliders {
        *base_name_counts.entry(glider.base_name()).or_default() += 1;
    }

    // Start with the preferred name of each glider
    let mut names: Vec<(NameKind, String)> = gliders
        .iter()
        .map(|glider| {
            let base_name = glider.base_name();
            if base_name_counts[&base_name] == 1 {
                return (NameKind::Base, base_name);
            }
            let detail = glider
                .serial_number
                .map(str::to_owned)
                .or_else(|| glider.since.map(|since| since.year().to_string()));
            match detail {
                Some(detail) => (NameKind::Detail, glider.name_with_suffix(&detail)),
                None => (NameKind::Id, glider.name_with_suffix(&format!("#{}", glider.id))),
            }
        })
        .collect();

    // Fall back to the ID for colliding names, until no name changes anymore
    loop {
        let mut indices_by_name: HashMap<&str, Vec<usize>> = HashMap::new();
        for (index, (_, name)) in names.iter().enumerate() {
            indices_by_name.entry(name).or_default().push(index);
        }
        let mut to_fall_back = vec![];
        for indices in indices_by_name.values().filter(|indices| indices.len() > 1) {
            let kinds = || indices.iter().map(|&index| names[index].0);
            let keep = if kinds().any(|kind| kind == NameKind::Id) {
                NameKind::Id
            } else {
                let best = kinds().min().unwrap();
                if kinds().filter(|&kind| kind == best).count() == 1 {
                    best
                } else {
                    NameKind::Id
                }
            };
            to_fall_back.extend(indices.iter().copied().filter(|&index| names[index].0 != keep));
        }
        if to_fall_back.is_empty() {
            break;
        }
        for index in to_fall_back {
            let glider = &gliders[index];
            names[index] = (NameKind::Id, glider.name_with_suffix(&format!("#{}", glider.id)));
        }
    }

    gliders
        .iter()
        .zip(names)
        .map(|(glider, (_, name))| (glider.id, name))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts<'a>(
        id: i32,
        size: Option<&'a str>,
        serial_number: Option<&'a str>,
        since_year: Option<i16>,
    ) -> GliderNameParts<'a> {
        GliderNameParts {
            id,
            manufacturer: "Advance",
            model: "Xi",
            size,
            serial_number,
            since: since_year.map(|year| civil::date(year, 3, 1)),
        }
    }

    #[test]
    fn unique_names_have_no_suffix() {
        let names = glider_names([
            parts(1, Some("21"), None, None),
            parts(2, Some("23"), None, None),
            parts(3, None, None, None),
        ]);
        assert_eq!(names[&1], "Advance Xi (21)");
        assert_eq!(names[&2], "Advance Xi (23)");
        assert_eq!(names[&3], "Advance Xi");
    }

    #[test]
    fn duplicate_names_get_serial_number_or_year() {
        let names = glider_names([
            parts(1, Some("23"), Some("XI-1234"), Some(2020)),
            parts(2, Some("23"), None, Some(2024)),
            parts(3, Some("21"), Some("XI-5678"), None),
        ]);
        assert_eq!(names[&1], "Advance Xi (23, XI-1234)");
        assert_eq!(names[&2], "Advance Xi (23, 2024)");
        assert_eq!(names[&3], "Advance Xi (21)");
    }

    #[test]
    fn duplicate_names_without_size() {
        let names = glider_names([parts(1, None, None, Some(2020)), parts(2, None, None, Some(2024))]);
        assert_eq!(names[&1], "Advance Xi (2020)");
        assert_eq!(names[&2], "Advance Xi (2024)");
    }

    #[test]
    fn missing_or_ambiguous_suffixes_fall_back_to_id() {
        let names = glider_names([
            parts(1, Some("23"), None, Some(2024)),
            parts(2, Some("23"), None, Some(2024)),
            parts(3, Some("23"), None, None),
            parts(4, Some("23"), None, Some(2020)),
        ]);
        assert_eq!(names[&1], "Advance Xi (23, #1)");
        assert_eq!(names[&2], "Advance Xi (23, #2)");
        assert_eq!(names[&3], "Advance Xi (23, #3)");
        assert_eq!(names[&4], "Advance Xi (23, 2020)");
    }

    #[test]
    fn suffixed_names_yield_to_base_names_of_other_gliders() {
        // Without a size, the serial number "23" makes the same name as the size 23
        let names = glider_names([
            parts(1, None, Some("23"), None),
            parts(2, None, Some("24"), None),
            parts(3, Some("23"), None, None),
        ]);
        assert_eq!(names[&1], "Advance Xi (#1)");
        assert_eq!(names[&2], "Advance Xi (24)");
        assert_eq!(names[&3], "Advance Xi (23)");
    }

    #[test]
    fn suffixed_names_yield_to_id_names() {
        // The serial number "#2" makes the same name as the ID of glider 2
        let names = glider_names([
            parts(1, Some("23"), Some("#2"), None),
            parts(2, Some("23"), None, None),
        ]);
        assert_eq!(names[&1], "Advance Xi (23, #1)");
        assert_eq!(names[&2], "Advance Xi (23, #2)");
    }
}

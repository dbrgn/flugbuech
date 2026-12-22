//! Glider names.
//!
//! A glider is named "<manufacturer> <model> (<size>)", or "<manufacturer>
//! <model>" if the size is unknown. If several gliders of a user share that
//! name, e.g. because the same model was bought twice, each of them gets a
//! suffix to tell them apart: the serial number if known, otherwise the year
//! it was acquired, otherwise its ID. For example "Advance Xi (23, XI-1234)"
//! and "Advance Xi (23, 2024)".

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

/// Name all gliders of a user, so that every name is unique. Returns a map
/// from glider ID to name.
pub fn glider_names<'a>(gliders: impl IntoIterator<Item = GliderNameParts<'a>>) -> HashMap<i32, String> {
    // Group the gliders by base name
    let mut groups: HashMap<String, Vec<GliderNameParts>> = HashMap::new();
    for glider in gliders {
        groups.entry(glider.base_name()).or_default().push(glider);
    }

    let mut names = HashMap::new();
    for (base_name, group) in groups {
        if let [glider] = group.as_slice() {
            names.insert(glider.id, base_name);
            continue;
        }

        // Prefer the serial number, then the year acquired. Fall back to the
        // ID if that is missing or not unique within the group.
        let suffixes: Vec<Option<String>> = group
            .iter()
            .map(|glider| {
                glider
                    .serial_number
                    .map(str::to_owned)
                    .or_else(|| glider.since.map(|since| since.year().to_string()))
            })
            .collect();
        for (glider, suffix) in group.iter().zip(&suffixes) {
            let suffix = match suffix {
                Some(suffix) if suffixes.iter().filter(|s| s.as_ref() == Some(suffix)).count() == 1 => {
                    suffix.clone()
                }
                _ => format!("#{}", glider.id),
            };
            names.insert(glider.id, glider.name_with_suffix(&suffix));
        }
    }
    names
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
}

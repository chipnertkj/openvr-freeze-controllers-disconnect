//! Loads device filters and writes `devices.json` in the driver directory.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use parking_lot::Mutex;

use crate::pose::{self, Identity};

/// Minimum time between file checks.
const POLL_INTERVAL: Duration = Duration::from_secs(2);

/// The device property a rule inspects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Field {
    /// Manufacturer name.
    Manufacturer,
    /// Model number.
    Model,
    /// Registered device type.
    Type,
    /// Input profile path.
    InputProfile,
}

/// A rule matching a device property without regard to ASCII case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Rule {
    /// The property to inspect.
    field: Field,
    /// The lowercase text to look for.
    value: String,
    /// Whether the text may appear anywhere in the property.
    partial: bool,
}

impl Rule {
    /// Parses one rule per line, skipping comments and unrecognized lines.
    pub(super) fn parse_all(text: &str) -> Vec<Self> {
        // Some Windows editors start files with a byte order mark.
        text.trim_start_matches('\u{feff}')
            .lines()
            .filter_map(Self::parse)
            .collect()
    }

    /// Parses `key=value` (whole value) or `key~=value` (part of the value).
    fn parse(line: &str) -> Option<Self> {
        let (key, value) = line.trim().split_once('=')?;
        let (key, partial) = key
            .strip_suffix('~')
            .map_or((key, false), |key| (key, true));
        let field = match key.trim() {
            "manufacturer" => Field::Manufacturer,
            "model" => Field::Model,
            "type" => Field::Type,
            "input_profile" => Field::InputProfile,
            _ => return None,
        };
        let value = value.trim().to_ascii_lowercase();
        (!value.is_empty()).then_some(Self {
            field,
            value,
            partial,
        })
    }

    /// Checks whether the rule applies to a device.
    pub(super) fn matches(&self, identity: &Identity) -> bool {
        let property = match self.field {
            Field::Manufacturer => &identity.manufacturer,
            Field::Model => &identity.model,
            Field::Type => &identity.device_type,
            Field::InputProfile => &identity.input_profile,
        }
        .to_ascii_lowercase();
        if self.partial {
            property.contains(&self.value)
        } else {
            property == self.value
        }
    }
}

/// How a controller matches the configured filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Decision {
    /// Freezing is permitted.
    Allowed,
    /// An allowlist is present and no rule matches.
    NotAllowed,
    /// An ignore rule matches.
    Ignored,
}

/// The device filters from the install directory.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Rules {
    /// The rules that include controllers.
    /// An absent file allows every controller.
    /// An empty file allows no controllers.
    pub(super) allowed: Option<Vec<Rule>>,
    /// The rules that exclude controllers.
    pub(super) ignored: Option<Vec<Rule>>,
}

impl Rules {
    /// Applies the allowlist first, then the ignore rules.
    pub(super) fn decision(&self, identity: &Identity) -> Decision {
        if self
            .allowed
            .as_ref()
            .is_some_and(|rules| !rules.iter().any(|rule| rule.matches(identity)))
        {
            Decision::NotAllowed
        } else if self
            .ignored
            .as_ref()
            .is_some_and(|rules| rules.iter().any(|rule| rule.matches(identity)))
        {
            Decision::Ignored
        } else {
            Decision::Allowed
        }
    }
}

/// Reloads a rule file, retaining the last successful rules on read errors.
fn reload_rules(path: &Path, rules: &mut Option<Vec<Rule>>) -> bool {
    let next = match fs::read_to_string(path) {
        Ok(text) => Some(Rule::parse_all(&text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(_) => return false,
    };
    if *rules == next {
        return false;
    }
    *rules = next;
    true
}

/// File state for the active driver.
#[derive(Debug)]
struct Watcher {
    /// The driver install directory.
    directory: PathBuf,
    /// When the files were last checked.
    checked: Instant,
    /// Last successfully loaded filters.
    rules: Rules,
    /// The latest device report.
    report: String,
    /// The report last written successfully.
    written: String,
}

impl Watcher {
    /// Reloads changed rules and writes a changed report.
    fn refresh(&mut self) {
        self.checked = Instant::now();
        let allowed_changed =
            reload_rules(&self.directory.join("allowed.txt"), &mut self.rules.allowed);
        let ignored_changed =
            reload_rules(&self.directory.join("ignored.txt"), &mut self.rules.ignored);
        if allowed_changed || ignored_changed {
            pose::set_rules(self.rules.clone());
        }
        if let Some(report) = pose::take_report() {
            self.report = report;
        }
        if self.report != self.written
            && fs::write(self.directory.join("devices.json"), &self.report).is_ok()
        {
            self.written.clone_from(&self.report);
        }
    }
}

/// The active watcher.
static WATCHER: Mutex<Option<Watcher>> = Mutex::new(None);

/// Loads the files in `directory` and begins watching them.
pub(super) fn start(directory: &Path) {
    let mut watcher = Watcher {
        directory: directory.into(),
        checked: Instant::now(),
        rules: Rules::default(),
        report: String::new(),
        written: String::new(),
    };
    watcher.refresh();
    *WATCHER.lock() = Some(watcher);
}

/// Checks the files if the poll interval has passed.
pub(super) fn poll() {
    if let Some(watcher) = WATCHER.lock().as_mut()
        && watcher.checked.elapsed() >= POLL_INTERVAL
    {
        watcher.refresh();
    }
}

/// Stops watching.
pub(super) fn stop() {
    *WATCHER.lock() = None;
}

/// Coverage for the ignore list format.
#[cfg(test)]
mod tests {
    use super::*;

    /// Comments, blank values and unknown keys add no rules.
    #[test]
    fn parses_only_known_rules() {
        let text = "\u{feff}# model=Commented\r\nmanufacturer = LucidVR\r\nmodel=\r\nserial=1\r\n";
        assert_eq!(Rule::parse_all(text).len(), 1);
    }

    /// `=` needs the whole value and `~=` accepts a part, ignoring case.
    #[test]
    fn matches_whole_or_partial_values() {
        let identity = Identity {
            device_type: "UDCAP/LHR-1".into(),
            ..Identity::default()
        };
        let matches = |line| Rule::parse_all(line)[0].matches(&identity);
        assert!(matches("type~=udcap"));
        assert!(matches("type=udcap/lhr-1"));
        assert!(!matches("type=udcap"));
        assert!(!matches("model~=udcap"));
    }

    /// The shipped ignore example matches the names reported by glove drivers.
    #[test]
    fn example_ignores_verified_glove_names() {
        let rules = Rule::parse_all(include_str!("../ignored.example.txt"));
        let matches = |identity: Identity| rules.iter().any(|rule| rule.matches(&identity));

        for manufacturer in ["LucidVR", "Diver-X"] {
            assert!(matches(Identity {
                manufacturer: manufacturer.into(),
                ..Identity::default()
            }));
        }
        for model in ["Contact Glove Left", "Contact Glove Right"] {
            assert!(matches(Identity {
                model: model.into(),
                ..Identity::default()
            }));
        }
        assert!(!matches(Identity {
            manufacturer: "Valve".into(),
            model: "Index Controller".into(),
            ..Identity::default()
        }));
        assert!(!matches(Identity {
            model: "Example Glove".into(),
            device_type: "vendor/UDCAP/controller".into(),
            ..Identity::default()
        }));
    }

    /// Missing and empty allowlists differ, and ignores override a match.
    #[test]
    fn applies_allowlist_before_ignores() {
        let identity = Identity {
            manufacturer: "Oculus".into(),
            model: "Oculus Quest3 (Left Controller)".into(),
            ..Identity::default()
        };
        let mut rules = Rules::default();
        assert_eq!(rules.decision(&identity), Decision::Allowed);

        rules.ignored = Some(Rule::parse_all("manufacturer=Oculus"));
        assert_eq!(rules.decision(&identity), Decision::Ignored);

        rules.allowed = Some(Vec::new());
        assert_eq!(rules.decision(&identity), Decision::NotAllowed);

        rules.allowed = Some(Rule::parse_all(include_str!("../allowed.example.txt")));
        assert_eq!(rules.decision(&identity), Decision::Ignored);

        rules.ignored = None;
        assert_eq!(rules.decision(&identity), Decision::Allowed);
        assert_eq!(rules.decision(&Identity::default()), Decision::NotAllowed);

        rules.allowed = None;
        assert_eq!(rules.decision(&Identity::default()), Decision::Allowed);
    }

    /// The shipped allowlist includes both controllers for each Quest model name.
    #[test]
    fn example_allows_quest_controller_models() {
        let rules = Rules {
            allowed: Some(Rule::parse_all(include_str!("../allowed.example.txt"))),
            ..Rules::default()
        };
        for model in [
            "Oculus Quest2",
            "Miramar",
            "Oculus Quest3",
            "Meta Quest 3",
            "Meta Quest 3S",
            "Meta Quest Pro",
        ] {
            for hand in ["Left", "Right"] {
                let identity = Identity {
                    model: format!("{model} ({hand} Controller)"),
                    ..Identity::default()
                };
                assert_eq!(rules.decision(&identity), Decision::Allowed, "{identity:?}");
            }
        }
        let index = Identity {
            model: "Knuckles Left".into(),
            ..Identity::default()
        };
        assert_eq!(rules.decision(&index), Decision::NotAllowed);
    }
}

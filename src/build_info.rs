//! Release identity embedded by CI; local builds use the Cargo version.

/// Returns the CI-provided release version, or the Cargo package version locally.
pub const fn version() -> &'static str {
    match option_env!("TURTLE64_RELEASE_VERSION") {
        Some(version) => version,
        None => env!("CARGO_PKG_VERSION"),
    }
}

/// Returns the CI-provided release channel, or `development` locally.
pub const fn channel() -> &'static str {
    match option_env!("TURTLE64_RELEASE_CHANNEL") {
        Some(channel) => channel,
        None => "development",
    }
}

/// Formats the version and channel, labeling Cargo versions below 1.0 pre-alpha.
pub fn display_version() -> String {
    format_version(version(), channel(), env!("CARGO_PKG_VERSION").starts_with("0."))
}

fn format_version(version: &str, channel: &str, prealpha: bool) -> String {
    if prealpha && channel != "prealpha" {
        format!("{version} ({channel}, pre-alpha)")
    } else if channel == "prealpha" {
        format!("{version} (pre-alpha)")
    } else {
        format!("{version} ({channel})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_release_stages() {
        assert_eq!(format_version("0.1.0", "prealpha", true), "0.1.0 (pre-alpha)");
        assert_eq!(format_version("2026.12.4.11", "nightly", true), "2026.12.4.11 (nightly, pre-alpha)");
        assert_eq!(format_version("2026.12.4.11", "nightly", false), "2026.12.4.11 (nightly)");
        assert_eq!(format_version("1.0.0", "stable", false), "1.0.0 (stable)");
    }
}

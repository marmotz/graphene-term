// Build version helpers, shared by `build.rs` (through `include!`) and the crate's tests.
// Keep this file free of `crate::` paths and `use` items so it compiles in both places.

/// Release channel of a build, selected by `GRAPHENE_CHANNEL` at build time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildChannel {
    Dev,
    Stable,
}

impl BuildChannel {
    /// Parses `GRAPHENE_CHANNEL`: unset or `dev` is a dev build, `stable` a stable one.
    pub fn parse(value: Option<&str>) -> Result<Self, String> {
        match value {
            None | Some("") | Some("dev") => Ok(Self::Dev),
            Some("stable") => Ok(Self::Stable),
            Some(other) => Err(format!(
                "invalid GRAPHENE_CHANNEL {other:?}: expected \"dev\" or \"stable\""
            )),
        }
    }
}

/// The package version to embed: `GRAPHENE_RELEASE_VERSION` (`X.Y.Z`) when set, so that
/// the screenshots of a release show its version before `Cargo.toml` holds it.
pub fn package_version<'a>(manifest: &'a str, release: Option<&'a str>) -> Result<&'a str, String> {
    let Some(release) = release.filter(|value| !value.is_empty()) else {
        return Ok(manifest);
    };
    let parts: Vec<&str> = release.split('.').collect();
    let is_number = |part: &&str| part.parse::<u64>().is_ok_and(|n| n.to_string() == **part);
    if parts.len() == 3 && parts.iter().all(is_number) {
        Ok(release)
    } else {
        Err(format!(
            "invalid GRAPHENE_RELEASE_VERSION {release:?}: expected X.Y.Z"
        ))
    }
}

/// Converts a number of days since 1970-01-01 to a proleptic Gregorian
/// `(year, month, day)` (Howard Hinnant's `civil_from_days`).
pub fn days_to_civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Formats a Unix timestamp as a UTC `YYYYMMDDHHMMSS` string.
pub fn utc_timestamp(epoch_secs: u64) -> String {
    let secs = epoch_secs as i64;
    let (year, month, day) = days_to_civil(secs.div_euclid(86_400));
    let rem = secs.rem_euclid(86_400);
    format!(
        "{year:04}{month:02}{day:02}{:02}{:02}{:02}",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

/// The version embedded in the binary: `<pkg>-dev.<UTC timestamp>` for a dev build,
/// `<pkg>` for a stable one.
pub fn build_version(pkg_version: &str, channel: BuildChannel, epoch_secs: u64) -> String {
    match channel {
        BuildChannel::Dev => format!("{pkg_version}-dev.{}", utc_timestamp(epoch_secs)),
        BuildChannel::Stable => pkg_version.to_string(),
    }
}

#[cfg(test)]
mod tests;

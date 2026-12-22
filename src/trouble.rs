//! Why the system refused something, in plain words and with what to do.

use crate::i18n::t;
use std::io;

/// The sentence for a kind of error. The words of the system are for the log:
/// see [`noted`].
pub fn plain(kind: io::ErrorKind) -> &'static str {
    use io::ErrorKind as Kind;
    t(match kind {
        Kind::StorageFull | Kind::QuotaExceeded => "cause_full",
        Kind::PermissionDenied => "cause_refused",
        Kind::ReadOnlyFilesystem => "cause_read_only",
        Kind::NotFound => "cause_missing",
        Kind::NotADirectory | Kind::IsADirectory | Kind::AlreadyExists => "cause_not_a_folder",
        Kind::InvalidFilename => "cause_name",
        _ => "cause_unknown",
    })
}

/// Writes `error` to the log, and gives back what the interface needs of it.
pub fn noted(what: &str, error: &io::Error) -> io::ErrorKind {
    tracing::warn!("{what}: {error}");
    error.kind()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::with_globals;

    #[test]
    fn the_usual_causes_are_told_without_the_words_of_the_system() {
        with_globals(|| {
            // Disk full, access refused, read only, missing, on Linux.
            #[cfg(target_os = "linux")]
            for (code, word) in [
                (28, "full"),
                (13, "allowed"),
                (30, "only be read"),
                (2, "no longer"),
            ] {
                let kind = io::Error::from_raw_os_error(code).kind();
                assert!(plain(kind).contains(word), "{code}: {}", plain(kind));
            }
            assert!(plain(io::ErrorKind::Other).contains("log"));
        });
    }
}

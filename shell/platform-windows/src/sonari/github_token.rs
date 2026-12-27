//! The GitHub token the updates are asked for with, while the repository is private. Pasted once in the
//! Settings, kept encrypted by the Windows account and sent to `api.github.com` alone.

use std::path::PathBuf;

use super::autofill::{seal, unseal};

/// GitHub's page for a new one, with everything filled in but which repository it is for.
pub(super) const NEW: &str = "https://github.com/settings/personal-access-tokens/new?name=Elsewhere&description=Updates+of+the+browser&contents=read&expires_in=365";

fn file() -> PathBuf {
    super::data_dir().join("github-token.dat")
}

pub(super) fn read() -> Option<String> {
    String::from_utf8(unseal(&std::fs::read(file()).ok()?)?).ok()
}

pub(super) fn is_kept() -> bool {
    file().is_file()
}

/// Keeps the token `text` is, if it is one.
pub(super) fn keep(text: &str) -> bool {
    let Some(token) = token_of(text) else {
        return false;
    };
    let _ = std::fs::create_dir_all(super::data_dir());
    seal(token.as_bytes()).is_some_and(|sealed| std::fs::write(file(), sealed).is_ok())
}

/// The token in `text`, as GitHub writes them. It becomes part of a request: nothing else gets in.
fn token_of(text: &str) -> Option<&str> {
    let text = text.trim();
    let known = ["github_pat_", "ghp_"].iter().any(|start| text.starts_with(start));
    (known && (20..=255).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_token_is_one() {
        assert_eq!(token_of("  github_pat_11ABCDEFG0123456789_abc\r\n"), Some("github_pat_11ABCDEFG0123456789_abc"));
        for bad in ["", "ghp_short", "hello there, this is no token", "ghp_0123456789012345\r\nHost: evil.example"] {
            assert_eq!(token_of(bad), None, "{bad}");
        }
    }
}

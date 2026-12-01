//! Detection of files that usually hold secrets (keys, tokens, credentials).
//!
//! Such files are still listed, so nothing is hidden from the user, but they are never selected
//! automatically and copying them asks for confirmation.

/// Folders whose whole content is treated as sensitive.
const SENSITIVE_DIRS: &[&str] = &[".ssh", ".aws", ".gnupg", ".azure", ".kube"];

/// Exact file names (compared in lower case).
const SENSITIVE_NAMES: &[&str] = &[
    ".npmrc",
    ".pypirc",
    ".netrc",
    "_netrc",
    ".git-credentials",
    ".htpasswd",
    "credentials.json",
    "service-account.json",
    "secrets.json",
    "secrets.yaml",
    "secrets.yml",
];

/// Extensions of key and certificate stores (lower case, without the dot).
const SENSITIVE_EXTENSIONS: &[&str] =
    &["pem", "key", "p12", "pfx", "jks", "keystore", "ppk", "kdbx"];

/// `.env` variants that are templates, not secrets.
const ENV_TEMPLATES: &[&str] = &["example", "sample", "template", "dist", "defaults"];

/// Private SSH key file name prefixes (the `.pub` halves are public).
const SSH_KEY_PREFIXES: &[&str] = &["id_rsa", "id_dsa", "id_ecdsa", "id_ed25519"];

/// True when the relative path (`/`-separated) looks like a secret-bearing file.
pub fn is_sensitive(rel: &str) -> bool {
    let mut parts = rel
        .split('/')
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>();
    let Some(name) = parts.pop() else {
        return false;
    };
    if parts.iter().any(|d| SENSITIVE_DIRS.contains(&d.as_str())) {
        return true;
    }
    if SENSITIVE_NAMES.contains(&name.as_str()) {
        return true;
    }
    if name == ".env" {
        return true;
    }
    if let Some(variant) = name.strip_prefix(".env.") {
        return !ENV_TEMPLATES
            .iter()
            .any(|t| variant == *t || variant.ends_with(&format!(".{t}")));
    }
    if SSH_KEY_PREFIXES.iter().any(|p| name.starts_with(p)) && !name.ends_with(".pub") {
        return true;
    }
    name.rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && SENSITIVE_EXTENSIONS.contains(&ext))
}

#[cfg(test)]
mod tests {
    use super::is_sensitive;

    #[test]
    fn flags_secret_files() {
        for p in [
            ".env",
            "app/.env.local",
            ".env.production",
            "certs/server.pem",
            "tls/private.KEY",
            "id_rsa",
            "home/.ssh/config",
            ".aws/credentials",
            "deploy/credentials.json",
            ".npmrc",
            "store.p12",
        ] {
            assert!(is_sensitive(p), "{p} should be sensitive");
        }
    }

    #[test]
    fn keeps_ordinary_files() {
        for p in [
            ".env.example",
            "config/.env.sample",
            ".env.local.example",
            "id_rsa.pub",
            "src/credentials.rs",
            "src/keys.rs",
            "docs/keyboard.md",
            "main.rs",
            ".pem",
        ] {
            assert!(!is_sensitive(p), "{p} should not be sensitive");
        }
    }
}

pub const SUDOERS_PATH: &str = "/etc/sudoers.d/power-manger";

/// Validate a Unix username before embedding it in `/etc/sudoers.d/power-manger`.
/// Allows only `[A-Za-z0-9._-]+`, non-empty, and must not start with `-`.
pub fn validate_username(username: &str) -> bool {
    if username.is_empty() || username.starts_with('-') {
        return false;
    }
    username
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Generate the strictly scoped sudoers rule permitting ONLY `pmset -a disablesleep 0` and `1`.
pub fn sudoers_rule(username: &str) -> Result<String, String> {
    if !validate_username(username) {
        return Err(format!(
            "Invalid macOS username for sudoers rule: {username:?}"
        ));
    }
    Ok(format!(
        "# Managed by Power Manager (power-manger). Remove via Settings > Revoke.\n\
         {username} ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep 0, /usr/bin/pmset -a disablesleep 1\n"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_safe_usernames_and_rejects_injection() {
        assert!(validate_username("heeyun.cho"));
        assert!(validate_username("alice_1"));
        assert!(validate_username("dev-user"));

        assert!(!validate_username(""));
        assert!(!validate_username("-root"));
        assert!(!validate_username("alice bob"));
        assert!(!validate_username("alice\nALL=(ALL) NOPASSWD: ALL"));
        assert!(!validate_username("alice;rm"));
        assert!(!validate_username("alice,bob"));
        assert!(!validate_username("alice'"));
        assert!(!validate_username("../etc"));
    }

    #[test]
    fn formats_strictly_scoped_sudoers_rule() {
        let rule = sudoers_rule("heeyun.cho").expect("valid username");
        assert!(rule.contains(
            "heeyun.cho ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep 0, /usr/bin/pmset -a disablesleep 1\n"
        ));
        assert!(sudoers_rule("bad user").is_err());
    }
}

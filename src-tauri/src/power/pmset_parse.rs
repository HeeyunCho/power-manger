use super::LID_ACTION_DO_NOTHING;

/// Parse `SleepDisabled` from `pmset -g` output.
/// Returns `1` when `SleepDisabled` is explicitly `1`, otherwise `0` (macOS omits the line when `0`).
pub fn parse_sleep_disabled(output: &str) -> u32 {
    for line in output.lines() {
        let mut parts = line.split_whitespace();
        if let (Some(key), Some(val)) = (parts.next(), parts.next()) {
            if key.eq_ignore_ascii_case("SleepDisabled") {
                return if val == "1" { 1 } else { 0 };
            }
        }
    }
    0
}

/// Convert macOS `SleepDisabled` (`1` = stay awake, `0` = sleep) to the shared
/// lid-action encoding (`0` = stay awake, `1` = sleep).
pub fn sleep_disabled_to_lid_action(sleep_disabled: u32) -> u32 {
    if sleep_disabled == 1 {
        LID_ACTION_DO_NOTHING
    } else {
        1
    }
}

/// Convert an `(ac, dc)` lid-action pair in shared encoding (`0` = stay awake, `1` = sleep)
/// to the single system-wide macOS `pmset -a disablesleep` argument (`1` or `0`).
pub fn lid_pair_to_disablesleep(ac: u32, dc: u32) -> u32 {
    if ac == LID_ACTION_DO_NOTHING || dc == LID_ACTION_DO_NOTHING {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sleep_disabled_when_present_or_absent() {
        let normal = "System-wide power settings:\nCurrently in use:\n lidwake              1\n sleep                1\n";
        assert_eq!(parse_sleep_disabled(normal), 0);

        let disabled = "System-wide power settings:\nCurrently in use:\n SleepDisabled        1\n lidwake              1\n";
        assert_eq!(parse_sleep_disabled(disabled), 1);

        let explicit_zero = "Currently in use:\n SleepDisabled        0\n";
        assert_eq!(parse_sleep_disabled(explicit_zero), 0);
    }

    #[test]
    fn maps_shared_lid_encoding_preserving_preexisting_disablesleep() {
        assert_eq!(sleep_disabled_to_lid_action(0), 1);
        assert_eq!(sleep_disabled_to_lid_action(1), 0);

        assert_eq!(lid_pair_to_disablesleep(LID_ACTION_DO_NOTHING, 1), 1);
        assert_eq!(lid_pair_to_disablesleep(1, LID_ACTION_DO_NOTHING), 1);
        assert_eq!(lid_pair_to_disablesleep(1, 1), 0);
        assert_eq!(lid_pair_to_disablesleep(0, 0), 1);
    }
}

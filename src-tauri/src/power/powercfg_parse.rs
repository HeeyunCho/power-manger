/// Parse a GUID like `381b4222-f694-41f0-9685-ff5bb260df2e` from `powercfg /getactivescheme`.
pub fn parse_active_scheme_guid(output: &str) -> Option<String> {
    for token in output.split_whitespace() {
        let cleaned = token.trim_matches(|c| c == '(' || c == ')' || c == ':');
        if cleaned.len() == 36 && cleaned.chars().filter(|&c| c == '-').count() == 4 {
            return Some(cleaned.to_string());
        }
    }
    None
}

/// Parse hex AC and DC power setting indices from `powercfg /qh SCHEME_CURRENT SUB_BUTTONS LIDACTION`.
/// Works across English, Korean, and other Windows locales by matching the last two `0x........` values.
pub fn parse_lid_action_values(output: &str) -> Option<(u32, u32)> {
    let mut hex_values: Vec<u32> = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(idx) = trimmed.rfind("0x") {
            let hex_part = trimmed[idx + 2..].split_whitespace().next().unwrap_or("");
            if hex_part.len() == 8 {
                if let Ok(val) = u32::from_str_radix(hex_part, 16) {
                    hex_values.push(val);
                }
            }
        }
    }
    if hex_values.len() >= 2 {
        let len = hex_values.len();
        Some((hex_values[len - 2], hex_values[len - 1]))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scheme_guid_english_and_korean() {
        let en = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)";
        let ko = "전원 구성표 GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (균형 조정)";
        assert_eq!(
            parse_active_scheme_guid(en).as_deref(),
            Some("381b4222-f694-41f0-9685-ff5bb260df2e")
        );
        assert_eq!(
            parse_active_scheme_guid(ko).as_deref(),
            Some("381b4222-f694-41f0-9685-ff5bb260df2e")
        );
    }

    #[test]
    fn parses_lid_action_values_locale_agnostically() {
        let sample = r#"
Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)
  Subgroup GUID: 4f971e89-eebd-4455-a8de-9e59040e7347  (Power buttons and lid)
    Power Setting GUID: 5ca83367-6e45-459f-a27b-476b1d01c936  (Lid close action)
      Possible Setting Index: 000
      Possible Setting Friendly Name: Do nothing
      Possible Setting Index: 001
      Possible Setting Friendly Name: Sleep
      Current AC Power Setting Index: 0x00000001
      Current DC Power Setting Index: 0x00000002
"#;
        assert_eq!(parse_lid_action_values(sample), Some((1, 2)));
    }
}

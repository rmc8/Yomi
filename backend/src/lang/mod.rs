use encoding_rs::WINDOWS_1252;
use whatlang::{detect, Lang};

fn char_to_cp1252_byte(ch: char) -> Option<u8> {
    if (ch as u32) <= 0xFF {
        return u8::try_from(ch as u32).ok();
    }
    let mut buf = [0u8; 4];
    let s = ch.encode_utf8(&mut buf);
    let (bytes, _, had_unmappable) = WINDOWS_1252.encode(s);
    if had_unmappable || bytes.len() != 1 {
        return None;
    }
    Some(bytes[0])
}

/// Attempts to repair UTF-8 text that was mis-decoded as Windows-1252/Latin-1 (mojibake).
#[must_use]
pub fn repair_mojibake(text: &str) -> String {
    let looks_mojibake = text.contains("ã€") || text.contains("ãƒ") || text.contains("ã‚");
    if !looks_mojibake {
        return text.to_string();
    }
    let Some(bytes) = text
        .chars()
        .map(char_to_cp1252_byte)
        .collect::<Option<Vec<u8>>>()
    else {
        return text.to_string();
    };
    match std::str::from_utf8(&bytes) {
        Ok(repaired) => repaired.to_string(),
        Err(_) => text.to_string(),
    }
}

fn contains_japanese_kana(text: &str) -> bool {
    text.chars()
        .any(|ch| matches!(ch, '\u{3040}'..='\u{309F}' | '\u{30A0}'..='\u{30FF}'))
}

fn contains_hangul(text: &str) -> bool {
    text.chars().any(|ch| matches!(ch, '\u{AC00}'..='\u{D7AF}'))
}

/// Detects a BCP-47 short language code (`ja`, `en`, `ko`, etc.) from plain text.
#[must_use]
pub fn detect_lang(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.chars().count() >= 12 {
        if let Some(info) = detect(trimmed) {
            let code = match info.lang() {
                Lang::Jpn => Some("ja"),
                Lang::Eng => Some("en"),
                Lang::Kor => Some("ko"),
                Lang::Spa => Some("es"),
                Lang::Por => Some("pt"),
                Lang::Fra => Some("fr"),
                Lang::Deu => Some("de"),
                _ => None,
            };
            if let Some(c) = code {
                return Some(c.to_string());
            }
        }
    }
    if contains_japanese_kana(trimmed) {
        return Some("ja".to_string());
    }
    if contains_hangul(trimmed) {
        return Some("ko".to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_lang_should_identify_japanese_text() {
        let sample = "これは日本語のサンプルテキストです。言語判定が正しく動作するかを確認します。";
        assert_eq!(detect_lang(sample).as_deref(), Some("ja"));
    }

    #[test]
    fn detect_lang_should_identify_short_japanese_by_kana() {
        assert_eq!(detect_lang("こんにちは").as_deref(), Some("ja"));
    }

    #[test]
    fn detect_lang_should_identify_english_text() {
        let sample = "This is a sample English paragraph used to verify language detection.";
        assert_eq!(detect_lang(sample).as_deref(), Some("en"));
    }

    #[test]
    fn repair_mojibake_should_restore_utf8_from_windows_1252() {
        let original = "『Destiny』の最新情報";
        let (broken, _, _) = WINDOWS_1252.decode(original.as_bytes());
        assert_eq!(repair_mojibake(&broken), original);
    }
}

use whatlang::{detect, Lang};

fn contains_japanese_kana(text: &str) -> bool {
    text.chars().any(|ch| {
        matches!(ch, '\u{3040}'..='\u{309F}' | '\u{30A0}'..='\u{30FF}')
    })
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
}

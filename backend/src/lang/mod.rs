use whatlang::{detect, Lang};

/// Detects a BCP-47 short language code (`ja`, `en`, `ko`, etc.) from plain text.
#[must_use]
pub fn detect_lang(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.chars().count() < 12 {
        return None;
    }
    let info = detect(trimmed)?;
    let code = match info.lang() {
        Lang::Jpn => "ja",
        Lang::Eng => "en",
        Lang::Kor => "ko",
        Lang::Spa => "es",
        Lang::Por => "pt",
        Lang::Fra => "fr",
        Lang::Deu => "de",
        _ => return None,
    };
    Some(code.to_string())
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
    fn detect_lang_should_identify_english_text() {
        let sample = "This is a sample English paragraph used to verify language detection.";
        assert_eq!(detect_lang(sample).as_deref(), Some("en"));
    }
}

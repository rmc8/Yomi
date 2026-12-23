use std::sync::atomic::{AtomicU8, Ordering};

/// Backend locale index. `0` is Japanese (default), followed by en/ko/es/pt/fr/de.
static LOCALE: AtomicU8 = AtomicU8::new(0);

fn locale_index(locale: &str) -> u8 {
    match locale
        .to_ascii_lowercase()
        .split(['-', '_'])
        .next()
        .unwrap_or("")
    {
        "ja" => 0,
        "ko" => 2,
        "es" => 3,
        "pt" => 4,
        "fr" => 5,
        "de" => 6,
        _ => 1,
    }
}

/// Updates the backend locale used for user-facing messages and OAuth pages.
pub fn set_locale(locale: &str) {
    LOCALE.store(locale_index(locale), Ordering::Relaxed);
}

/// Returns the short HTML `lang` code for the current backend locale.
#[must_use]
pub fn html_lang() -> &'static str {
    match LOCALE.load(Ordering::Relaxed) {
        0 => "ja",
        1 => "en",
        2 => "ko",
        3 => "es",
        4 => "pt",
        5 => "fr",
        _ => "de",
    }
}

fn table(index: u8) -> &'static [(&'static str, &'static str)] {
    match index {
        0 => JA,
        1 => EN,
        2 => KO,
        3 => ES,
        4 => PT,
        5 => FR,
        _ => DE,
    }
}

/// Translates `key` for the current backend locale, with optional `{name}` parameters.
#[must_use]
pub fn tf(key: &str, params: &[(&str, &str)]) -> String {
    let value = lookup(LOCALE.load(Ordering::Relaxed), key);
    apply_params(value, params)
}

/// Translates `key` for an explicit locale, with optional `{name}` parameters.
#[must_use]
pub fn tf_for(locale: &str, key: &str, params: &[(&str, &str)]) -> String {
    let value = lookup(locale_index(locale), key);
    apply_params(value, params)
}

/// Returns the HTML lang code for an explicit locale.
#[must_use]
pub fn html_lang_for(locale: &str) -> &'static str {
    match locale_index(locale) {
        0 => "ja",
        1 => "en",
        2 => "ko",
        3 => "es",
        4 => "pt",
        5 => "fr",
        _ => "de",
    }
}

fn lookup(index: u8, key: &str) -> &'static str {
    table(index)
        .iter()
        .chain(EN.iter())
        .find_map(|(candidate, value)| (*candidate == key).then_some(*value))
        .unwrap_or("")
}

fn apply_params(value: &'static str, params: &[(&str, &str)]) -> String {
    let mut rendered = value.to_string();
    for (name, replacement) in params {
        rendered = rendered.replace(&format!("{{{name}}}"), replacement);
    }
    rendered
}

const JA: &[(&str, &str)] = &[
    (
        "error.no_active_account",
        "ログイン中のアカウントがありません",
    ),
    (
        "error.session_missing",
        "保存されたセッションがありません。再ログインしてください",
    ),
    (
        "error.invalid_scheduled_at",
        "予約投稿日時の形式が不正です: {detail}",
    ),
    ("error.title_required", "タイトルを入力してください"),
    ("error.invalid_record", "既存レコードの形式が不正です"),
    (
        "error.unsupported_content",
        "未対応の content 形式（{type}）の記事は Yomi では編集できません",
    ),
    (
        "error.site_required",
        "公開先の Publication を選択してください",
    ),
    (
        "error.mochott_profile_required",
        "Mochott プロフィール（site.mochott.profile/self）が見つかりません",
    ),
    ("error.empty_image", "画像が空です"),
    (
        "error.image_too_large_5mb",
        "画像サイズは 5MB 以下にしてください",
    ),
    (
        "error.image_too_large_10mb",
        "画像サイズは 10MB 以下にしてください",
    ),
    ("error.untitled_draft", "無題の下書き"),
    (
        "error.no_documents_cached",
        "キャッシュされた記事がありません",
    ),
    (
        "error.no_canonical_url",
        "この記事には正規 URL がありません",
    ),
    (
        "error.unsupported_scheme",
        "対応していない URL スキームです: {scheme}",
    ),
    ("error.missing_host", "URL にホストがありません"),
    ("error.localhost_disallowed", "localhost は使用できません"),
    (
        "error.private_ip_disallowed",
        "プライベート IP は使用できません: {ip}",
    ),
    (
        "error.article_too_large",
        "記事の HTML が 5MB を超えています",
    ),
    ("oauth.complete_title", "ログインが完了しました"),
    (
        "oauth.complete_body",
        "このタブを閉じて Yomi に戻ってください。",
    ),
];

const EN: &[(&str, &str)] = &[
    (
        "error.no_active_account",
        "No signed-in account is available.",
    ),
    (
        "error.session_missing",
        "No saved session was found. Please sign in again.",
    ),
    (
        "error.invalid_scheduled_at",
        "Invalid scheduled publish date: {detail}",
    ),
    ("error.title_required", "Please enter a title."),
    (
        "error.invalid_record",
        "The existing record format is invalid.",
    ),
    (
        "error.unsupported_content",
        "Articles with unsupported content format ({type}) cannot be edited in Yomi.",
    ),
    (
        "error.site_required",
        "Please select a Publication to publish to.",
    ),
    (
        "error.mochott_profile_required",
        "No Mochott profile (site.mochott.profile/self) was found.",
    ),
    ("error.empty_image", "The image is empty."),
    (
        "error.image_too_large_5mb",
        "Image size must be 5MB or less.",
    ),
    (
        "error.image_too_large_10mb",
        "Image size must be 10MB or less.",
    ),
    ("error.untitled_draft", "Untitled draft"),
    (
        "error.no_documents_cached",
        "No cached documents are available.",
    ),
    (
        "error.no_canonical_url",
        "This document has no canonical URL.",
    ),
    (
        "error.unsupported_scheme",
        "Unsupported URL scheme: {scheme}",
    ),
    ("error.missing_host", "The URL has no host."),
    ("error.localhost_disallowed", "localhost is not allowed."),
    (
        "error.private_ip_disallowed",
        "Private IP addresses are not allowed: {ip}",
    ),
    ("error.article_too_large", "The article HTML exceeds 5MB."),
    ("oauth.complete_title", "Login complete"),
    (
        "oauth.complete_body",
        "You can close this tab and return to Yomi.",
    ),
];

const KO: &[(&str, &str)] = &[
    ("error.no_active_account", "로그인된 계정이 없습니다."),
    (
        "error.session_missing",
        "저장된 세션이 없습니다. 다시 로그인해 주세요.",
    ),
    (
        "error.invalid_scheduled_at",
        "예약 게시 일시 형식이 올바르지 않습니다: {detail}",
    ),
    ("error.title_required", "제목을 입력해 주세요."),
    (
        "error.invalid_record",
        "기존 레코드 형식이 올바르지 않습니다.",
    ),
    (
        "error.unsupported_content",
        "지원하지 않는 content 형식({type})의 글은 Yomi에서 편집할 수 없습니다.",
    ),
    ("error.site_required", "게시할 Publication을 선택해 주세요."),
    (
        "error.mochott_profile_required",
        "Mochott 프로필(site.mochott.profile/self)을 찾을 수 없습니다.",
    ),
    ("error.empty_image", "이미지가 비어 있습니다."),
    (
        "error.image_too_large_5mb",
        "이미지 크기는 5MB 이하여야 합니다.",
    ),
    (
        "error.image_too_large_10mb",
        "이미지 크기는 10MB 이하여야 합니다.",
    ),
    ("error.untitled_draft", "제목 없는 초안"),
    ("error.no_documents_cached", "캐시된 문서가 없습니다."),
    ("error.no_canonical_url", "이 문서에는 정식 URL이 없습니다."),
    (
        "error.unsupported_scheme",
        "지원하지 않는 URL 스킴입니다: {scheme}",
    ),
    ("error.missing_host", "URL에 호스트가 없습니다."),
    (
        "error.localhost_disallowed",
        "localhost는 사용할 수 없습니다.",
    ),
    (
        "error.private_ip_disallowed",
        "사설 IP 주소는 사용할 수 없습니다: {ip}",
    ),
    ("error.article_too_large", "기사 HTML이 5MB를 초과합니다."),
    ("oauth.complete_title", "로그인이 완료되었습니다"),
    ("oauth.complete_body", "이 탭을 닫고 Yomi로 돌아가세요."),
];

const ES: &[(&str, &str)] = &[
    ("error.no_active_account", "No hay ninguna cuenta iniciada."),
    (
        "error.session_missing",
        "No se encontró una sesión guardada. Vuelve a iniciar sesión.",
    ),
    (
        "error.invalid_scheduled_at",
        "La fecha de publicación programada no es válida: {detail}",
    ),
    ("error.title_required", "Introduce un título."),
    (
        "error.invalid_record",
        "El formato del registro existente no es válido.",
    ),
    (
        "error.unsupported_content",
        "Los artículos con formato de contenido no compatible ({type}) no se pueden editar en Yomi.",
    ),
    (
        "error.site_required",
        "Selecciona una Publication de destino.",
    ),
    (
        "error.mochott_profile_required",
        "No se encontró un perfil de Mochott (site.mochott.profile/self).",
    ),
    ("error.empty_image", "La imagen está vacía."),
    (
        "error.image_too_large_5mb",
        "El tamaño de la imagen debe ser de 5 MB o menos.",
    ),
    (
        "error.image_too_large_10mb",
        "El tamaño de la imagen debe ser de 10 MB o menos.",
    ),
    ("error.untitled_draft", "Borrador sin título"),
    ("error.no_documents_cached", "No hay documentos en caché."),
    ("error.no_canonical_url", "Este documento no tiene URL canónica."),
    (
        "error.unsupported_scheme",
        "Esquema de URL no compatible: {scheme}",
    ),
    ("error.missing_host", "La URL no tiene host."),
    ("error.localhost_disallowed", "No se permite localhost."),
    (
        "error.private_ip_disallowed",
        "No se permiten direcciones IP privadas: {ip}",
    ),
    ("error.article_too_large", "El HTML del artículo supera los 5 MB."),
    ("oauth.complete_title", "Inicio de sesión completado"),
    (
        "oauth.complete_body",
        "Puedes cerrar esta pestaña y volver a Yomi.",
    ),
];

const PT: &[(&str, &str)] = &[
    ("error.no_active_account", "Nenhuma conta conectada."),
    (
        "error.session_missing",
        "Nenhuma sessão salva encontrada. Faça login novamente.",
    ),
    (
        "error.invalid_scheduled_at",
        "Data de publicação agendada inválida: {detail}",
    ),
    ("error.title_required", "Digite um título."),
    (
        "error.invalid_record",
        "O formato do registro existente é inválido.",
    ),
    (
        "error.unsupported_content",
        "Artigos com formato de conteúdo não suportado ({type}) não podem ser editados no Yomi.",
    ),
    (
        "error.site_required",
        "Selecione uma Publication de destino.",
    ),
    (
        "error.mochott_profile_required",
        "Nenhum perfil do Mochott (site.mochott.profile/self) foi encontrado.",
    ),
    ("error.empty_image", "A imagem está vazia."),
    (
        "error.image_too_large_5mb",
        "O tamanho da imagem deve ser de 5 MB ou menos.",
    ),
    (
        "error.image_too_large_10mb",
        "O tamanho da imagem deve ser de 10 MB ou menos.",
    ),
    ("error.untitled_draft", "Rascunho sem título"),
    (
        "error.no_documents_cached",
        "Nenhum documento em cache disponível.",
    ),
    (
        "error.no_canonical_url",
        "Este documento não tem URL canônica.",
    ),
    (
        "error.unsupported_scheme",
        "Esquema de URL não suportado: {scheme}",
    ),
    ("error.missing_host", "A URL não tem host."),
    ("error.localhost_disallowed", "localhost não é permitido."),
    (
        "error.private_ip_disallowed",
        "Endereços IP privados não são permitidos: {ip}",
    ),
    ("error.article_too_large", "O HTML do artigo excede 5 MB."),
    ("oauth.complete_title", "Login concluído"),
    (
        "oauth.complete_body",
        "Você pode fechar esta aba e voltar para o Yomi.",
    ),
];

const FR: &[(&str, &str)] = &[
    ("error.no_active_account", "Aucun compte connecté."),
    (
        "error.session_missing",
        "Aucune session enregistrée. Veuillez vous reconnecter.",
    ),
    (
        "error.invalid_scheduled_at",
        "Date de publication programmée invalide : {detail}",
    ),
    ("error.title_required", "Veuillez saisir un titre."),
    (
        "error.invalid_record",
        "Le format de l’enregistrement existant est invalide.",
    ),
    (
        "error.unsupported_content",
        "Les articles au format de contenu non pris en charge ({type}) ne peuvent pas être modifiés dans Yomi.",
    ),
    (
        "error.site_required",
        "Veuillez sélectionner une Publication de destination.",
    ),
    (
        "error.mochott_profile_required",
        "Aucun profil Mochott (site.mochott.profile/self) trouvé.",
    ),
    ("error.empty_image", "L’image est vide."),
    (
        "error.image_too_large_5mb",
        "La taille de l’image doit être inférieure ou égale à 5 Mo.",
    ),
    (
        "error.image_too_large_10mb",
        "La taille de l’image doit être inférieure ou égale à 10 Mo.",
    ),
    ("error.untitled_draft", "Brouillon sans titre"),
    ("error.no_documents_cached", "Aucun document en cache."),
    ("error.no_canonical_url", "Ce document n’a pas d’URL canonique."),
    (
        "error.unsupported_scheme",
        "Schéma d’URL non pris en charge : {scheme}",
    ),
    ("error.missing_host", "L’URL n’a pas d’hôte."),
    ("error.localhost_disallowed", "localhost n’est pas autorisé."),
    (
        "error.private_ip_disallowed",
        "Les adresses IP privées ne sont pas autorisées : {ip}",
    ),
    ("error.article_too_large", "Le HTML de l’article dépasse 5 Mo."),
    ("oauth.complete_title", "Connexion terminée"),
    (
        "oauth.complete_body",
        "Vous pouvez fermer cet onglet et revenir à Yomi.",
    ),
];

const DE: &[(&str, &str)] = &[
    ("error.no_active_account", "Kein angemeldetes Konto vorhanden."),
    (
        "error.session_missing",
        "Keine gespeicherte Sitzung gefunden. Bitte erneut anmelden.",
    ),
    (
        "error.invalid_scheduled_at",
        "Ungültiges geplantes Veröffentlichungsdatum: {detail}",
    ),
    ("error.title_required", "Bitte einen Titel eingeben."),
    (
        "error.invalid_record",
        "Das Format des vorhandenen Datensatzes ist ungültig.",
    ),
    (
        "error.unsupported_content",
        "Artikel mit nicht unterstütztem content-Format ({type}) können in Yomi nicht bearbeitet werden.",
    ),
    (
        "error.site_required",
        "Bitte eine Ziel-Publication auswählen.",
    ),
    (
        "error.mochott_profile_required",
        "Kein Mochott-Profil (site.mochott.profile/self) gefunden.",
    ),
    ("error.empty_image", "Das Bild ist leer."),
    (
        "error.image_too_large_5mb",
        "Die Bildgröße muss 5 MB oder weniger betragen.",
    ),
    (
        "error.image_too_large_10mb",
        "Die Bildgröße muss 10 MB oder weniger betragen.",
    ),
    ("error.untitled_draft", "Unbenannter Entwurf"),
    ("error.no_documents_cached", "Keine zwischengespeicherten Artikel vorhanden."),
    ("error.no_canonical_url", "Dieses Dokument hat keine kanonische URL."),
    (
        "error.unsupported_scheme",
        "Nicht unterstütztes URL-Schema: {scheme}",
    ),
    ("error.missing_host", "Die URL hat keinen Host."),
    ("error.localhost_disallowed", "localhost ist nicht erlaubt."),
    (
        "error.private_ip_disallowed",
        "Private IP-Adressen sind nicht erlaubt: {ip}",
    ),
    ("error.article_too_large", "Das Artikel-HTML überschreitet 5 MB."),
    ("oauth.complete_title", "Anmeldung abgeschlossen"),
    (
        "oauth.complete_body",
        "Du kannst diesen Tab schließen und zu Yomi zurückkehren.",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_locales_should_define_the_same_keys() {
        for (key, _) in JA {
            for locale in ["ja", "en", "ko", "es", "pt", "fr", "de"] {
                assert!(
                    !tf_for(locale, key, &[]).is_empty(),
                    "missing {key} for {locale}"
                );
            }
        }
    }

    #[test]
    fn should_replace_named_parameters() {
        assert_eq!(
            tf_for("en", "error.unsupported_content", &[("type", "pub.leaflet.content")]),
            "Articles with unsupported content format (pub.leaflet.content) cannot be edited in Yomi."
        );
        assert_eq!(
            tf_for("ja", "error.invalid_scheduled_at", &[("detail", "bad")]),
            "予約投稿日時の形式が不正です: bad"
        );
    }
}

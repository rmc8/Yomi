use super::*;
use chrono::Utc;
use rusqlite::params;

impl Database {
    /// Seeds initial mock articles when the database is empty so Phase 1 UI can be exercised.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the database cannot be locked or written.
    pub fn seed_mock_data_if_empty(&self) -> Result<(), AppError> {
        let conn = self.conn.lock().map_err(|_| AppError::Lock)?;
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM documents", [], |r| r.get(0))?;
        if count > 0 {
            return Ok(());
        }

        let now = Utc::now().to_rfc3339();
        let mocks = [
            (
                "at://did:plc:mock1/site.standard.document/3yomi00001",
                "did:plc:mock1",
                "at://did:plc:mock1/site.standard.publication/pub1",
                "mochott.site",
                "Yomi の開発をはじめました",
                "https://mochott.site/k.rmc-8.com/yomi-start",
                "AT Protocol の Standard.site に向けたデスクトップリーダー＆エディタの設計メモ。",
                "Yomi は Tauri v2 + Rust + SvelteKit で構築しているデスクトップアプリです。API 通信や SQLite キャッシュ、FTS5 全文検索を Rust 側に集約し、フロントエンドは美しい読み書き体験に専念します。\n\n本記事は Phase 1 のローカル SQLite + FTS5 動作確認用のモックデータです。",
                "2026-12-20T09:00:00Z",
                "ja",
                r#"["tauri","rust","standard.site"]"#,
            ),
            (
                "at://did:plc:mock2/site.standard.document/3yomi00002",
                "did:plc:mock2",
                "at://did:plc:mock2/site.standard.publication/pub2",
                "rmc-8.com",
                "日本語全文検索と FTS5 trigram の使いどころ",
                "https://rmc-8.com/diary/fts5-trigram",
                "2文字以下のキーワードを LIKE 検索へフォールバックする実践パターン。",
                "SQLite の FTS5 trigram トークナイザは 3 文字以上の日本語部分一致に非常に強力です。一方で「本」「AI」「Go」のような 1〜2 文字の検索語にはヒットしません。\n\nYomi ではトリム後の文字数が 3 文字以上なら FTS5、2 文字以下なら LIKE 検索へ自動分岐するシンプルなルールを採用しています。",
                "2026-12-21T12:30:00Z",
                "ja",
                r#"["sqlite","fts5","search"]"#,
            ),
            (
                "at://did:plc:mock3/site.standard.document/3yomi00003",
                "did:plc:mock3",
                "at://did:plc:mock3/site.standard.publication/pub3",
                "standard.site",
                "Designing interoperable long-form writing on AT Protocol",
                "https://standard.site/docs/introduction/",
                "How site.standard.publication and site.standard.document enable portable blogs.",
                "Standard.site splits responsibilities between core metadata and open content unions. Any client can read records directly from a user's PDS, whether the author publishes through Leaflet, pckt.blog, Offprint, mochott, or a static site generator.",
                "2026-12-22T15:00:00Z",
                "en",
                r#"["atproto","standard.site","lexicon"]"#,
            ),
        ];

        for (uri, did, site_ref, domain, title, url, desc, body, published_at, lang, tags) in mocks
        {
            conn.execute(
                "INSERT INTO documents (
                    uri, author_did, site_ref, source_domain, title, canonical_url,
                    description, text_content, published_at, lang, tags_json, synced_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    uri,
                    did,
                    site_ref,
                    domain,
                    title,
                    url,
                    desc,
                    body,
                    published_at,
                    lang,
                    tags,
                    now
                ],
            )?;
            conn.execute(
                "INSERT INTO documents_fts (uri, title, description, text_content, tags_json)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![uri, title, desc, body, tags],
            )?;
        }

        Ok(())
    }
}

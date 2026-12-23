export interface DocumentRecord {
  uri: string;
  author_did: string;
  author_handle: string | null;
  site_ref: string;
  source_domain: string | null;
  title: string;
  canonical_url: string | null;
  description: string | null;
  text_content: string | null;
  extracted_html: string | null;
  published_at: string;
  lang: string | null;
  tags_json: string | null;
  cover_image_url?: string | null;
  is_read: boolean;
  is_bookmarked: boolean;
  bookmarked_at: string | null;
  scroll_position: number;
  synced_at: string;
  content_length: number;
  content_type: string | null;
  labels_json: string | null;
}

export interface MutedActor {
  did: string;
  handle: string | null;
  muted_at: string;
  source: string;
}

export interface DocumentFilter {
  scope?: "following" | "discover" | "all";
  author_did?: string;
  only_unread?: boolean;
  only_bookmarked?: boolean;
  lang?: string;
  include_future?: boolean;
  limit?: number;
  offset?: number;
}

export interface ActorSearchResult {
  did: string;
  handle: string;
  display_name: string | null;
  avatar: string | null;
}

export interface AccountSummary {
  did: string;
  handle: string;
  pds_url: string;
  auth_type: string;
  is_active: boolean;
}

export interface DraftRecord {
  id: string;
  account_did: string;
  target_site_ref: string | null;
  remote_uri: string | null;
  title: string;
  slug: string | null;
  body_markdown: string;
  tags_json: string | null;
  description: string | null;
  cover_image_json: string | null;
  scheduled_at: string | null;
  updated_at: string;
}

export interface DraftVersion {
  id: string;
  draft_id: string;
  title: string;
  slug: string | null;
  body_markdown: string;
  tags_json: string | null;
  created_at: string;
}

export interface DraftInput {
  id?: string | null;
  account_did: string;
  target_site_ref?: string | null;
  title: string;
  slug?: string | null;
  body_markdown: string;
  tags_json?: string | null;
  description?: string | null;
  cover_image_json?: string | null;
  scheduled_at?: string | null;
}

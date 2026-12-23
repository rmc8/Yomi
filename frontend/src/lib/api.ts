import { invoke } from "@tauri-apps/api/core";
import type {
  AccountSummary,
  ActorSearchResult,
  DocumentFilter,
  DocumentRecord,
  DraftInput,
  DraftRecord,
  DraftVersion,
  MutedActor
} from "./types";

export function formatError(err: unknown): string {
  if (typeof err === "string") return err;
  if (err && typeof err === "object") {
    const record = err as { code?: unknown; message?: unknown };
    if (typeof record.message === "string") {
      return typeof record.code === "string"
        ? `[${record.code}] ${record.message}`
        : record.message;
    }
  }
  return String(err);
}

export function listDocuments(filter?: DocumentFilter): Promise<DocumentRecord[]> {
  return invoke<DocumentRecord[]>("documents_list", { filter: filter ?? null });
}

export function getDocument(uri: string): Promise<DocumentRecord> {
  return invoke<DocumentRecord>("documents_get", { uri });
}

export function searchDocuments(query: string, filter?: DocumentFilter): Promise<DocumentRecord[]> {
  return invoke<DocumentRecord[]>("documents_search", { query, filter: filter ?? null });
}

export function randomDocument(): Promise<DocumentRecord> {
  return invoke<DocumentRecord>("documents_random");
}

export function setRead(uri: string, isRead: boolean): Promise<void> {
  return invoke<void>("reading_state_set_read", { uri, isRead });
}

export function setBookmark(uri: string, isBookmarked: boolean): Promise<string | null> {
  return invoke<string | null>("reading_state_set_bookmark", { uri, isBookmarked });
}

export function setScrollPosition(uri: string, position: number): Promise<void> {
  return invoke<void>("reading_state_set_scroll", { uri, position });
}

export function syncReadingState(): Promise<number> {
  return invoke<number>("reading_state_sync");
}

export interface LinkPreview {
  url: string;
  title: string | null;
  description: string | null;
  image: string | null;
  site_name: string | null;
}

export function linkPreview(url: string): Promise<LinkPreview> {
  return invoke<LinkPreview>("link_preview", { url });
}

export function syncActor(handleOrDid: string): Promise<number> {
  return invoke<number>("documents_sync_actor", { handleOrDid });
}

export function syncSubscriptions(): Promise<number> {
  return invoke<number>("documents_sync_subscriptions");
}

export function uploadCover(data: number[], mimeType: string): Promise<unknown> {
  return invoke<unknown>("documents_upload_cover", { data, mimeType });
}

export interface UploadedImage {
  url: string;
  blob: unknown;
  record_uri: string;
}

export function uploadImage(data: number[], mimeType: string): Promise<UploadedImage> {
  return invoke<UploadedImage>("documents_upload_image", { data, mimeType });
}

export function setBackendLocale(locale: string): Promise<void> {
  return invoke<void>("settings_set_locale", { locale });
}

export function fetchReader(uri: string): Promise<DocumentRecord> {
  return invoke<DocumentRecord>("documents_fetch_reader", { uri });
}

export function searchActors(query: string): Promise<ActorSearchResult[]> {
  return invoke<ActorSearchResult[]>("actors_search", { query });
}

export function fetchDiscover(limit = 200): Promise<number> {
  return invoke<number>("documents_fetch_discover", { limit });
}

export function discoverSearch(
  query: string,
  filter?: DocumentFilter,
  limit = 50
): Promise<DocumentRecord[]> {
  return invoke<DocumentRecord[]>("discover_search", {
    query,
    limit,
    filter: filter ?? null
  });
}

export function loginAppPassword(handle: string, password: string): Promise<AccountSummary> {
  return invoke<AccountSummary>("auth_login_app_password", { handle, password });
}

export function loginOAuth(handle: string, locale?: string): Promise<AccountSummary> {
  return invoke<AccountSummary>("auth_login_oauth", { handle, locale: locale ?? null });
}

export function listAccounts(): Promise<AccountSummary[]> {
  return invoke<AccountSummary[]>("accounts_list");
}

export function switchAccount(did: string): Promise<void> {
  return invoke<void>("accounts_switch", { did });
}

export function logoutAccount(did: string): Promise<void> {
  return invoke<void>("auth_logout", { did });
}

export function listDrafts(): Promise<DraftRecord[]> {
  return invoke<DraftRecord[]>("drafts_list");
}

export function saveDraft(input: DraftInput): Promise<DraftRecord> {
  return invoke<DraftRecord>("drafts_save", { input });
}

export function deleteDraft(id: string): Promise<void> {
  return invoke<void>("drafts_delete", { id });
}

export function listDraftVersions(draftId: string): Promise<DraftVersion[]> {
  return invoke<DraftVersion[]>("draft_versions_list", { draftId });
}

export function restoreDraftVersion(versionId: string): Promise<DraftRecord> {
  return invoke<DraftRecord>("draft_version_restore", { versionId });
}

export interface ReconcileReport {
  remote: number;
  local: number;
  missing_local: number;
  stale_local: number;
}

export function reconcileAuthor(handleOrDid: string): Promise<ReconcileReport> {
  return invoke<ReconcileReport>("documents_reconcile", { handleOrDid });
}

export function cacheImage(url: string): Promise<string> {
  return invoke<string>("image_cache_fetch", { url });
}

export function exportData(format: "zip" | "json"): Promise<string> {
  return invoke<string>("export_data", { format });
}

export function importData(source: string, path: string): Promise<number> {
  return invoke<number>("import_data", { source, path });
}

export interface PublishDocumentInput {
  title: string;
  slug?: string | null;
  body_markdown: string;
  tags: string[];
  site_uri?: string | null;
  description?: string | null;
  scheduled_at?: string | null;
  cover_image?: unknown | null;
  remove_cover_image?: boolean;
  mirror_mochott?: boolean;
}

export interface PublishDocumentResult {
  uri: string;
  cid: string;
  mochott_uri?: string | null;
}

export function getMochottMirror(uri: string): Promise<string | null> {
  return invoke<string | null>("mochott_mirror_get", { uri });
}

export function publishDocument(input: PublishDocumentInput): Promise<PublishDocumentResult> {
  return invoke<PublishDocumentResult>("documents_publish", { input });
}

export function updateDocument(
  uri: string,
  input: PublishDocumentInput
): Promise<PublishDocumentResult> {
  return invoke<PublishDocumentResult>("documents_update", { uri, input });
}

export function deleteRemoteDocument(uri: string): Promise<void> {
  return invoke<void>("documents_delete_remote", { uri });
}

export interface PublicationRecord {
  uri: string;
  author_did: string;
  url: string;
  name: string;
  description: string | null;
  show_in_discover: boolean | null;
  synced_at: string;
}

export function listPublications(authorDid: string): Promise<PublicationRecord[]> {
  return invoke<PublicationRecord[]>("publications_list", { authorDid });
}

export interface CreatePublicationInput {
  url: string;
  name: string;
  description?: string | null;
}

export function createPublication(input: CreatePublicationInput): Promise<PublicationRecord> {
  return invoke<PublicationRecord>("publications_create", { input });
}

export function subscribePublication(publicationUri: string): Promise<PublishDocumentResult> {
  return invoke<PublishDocumentResult>("publications_subscribe", { publicationUri });
}

export interface SubscriptionRecord {
  uri: string;
  publication_uri: string;
  publication_did: string;
}

export function listSubscriptions(handleOrDid: string): Promise<SubscriptionRecord[]> {
  return invoke<SubscriptionRecord[]>("subscriptions_list", { handleOrDid });
}

export function unsubscribePublication(
  subscriptionUri: string,
  publicationUri: string | null
): Promise<number> {
  return invoke<number>("publications_unsubscribe", { subscriptionUri, publicationUri });
}

export interface BackgroundSyncReport {
  synced: number;
  new_count: number;
  new_uris: string[];
  unread: number;
}

export function backgroundSyncTick(): Promise<BackgroundSyncReport> {
  return invoke<BackgroundSyncReport>("background_sync_tick");
}

export function unreadDocumentCount(): Promise<number> {
  return invoke<number>("unread_document_count");
}

export function updateTrayUnread(count: number): Promise<void> {
  return invoke<void>("update_tray_unread", { count });
}

export function showDesktopNotification(
  id: number,
  title: string,
  body: string,
  target: string,
  subject: string | null = null
): Promise<void> {
  return invoke<void>("show_desktop_notification", { id, title, body, target, subject });
}

export interface RemoteImageRecord {
  uri: string;
  cid: string;
  blob_mime_type: string | null;
  blob_size: number | null;
  created_at: string | null;
}

export function listRemoteImages(): Promise<RemoteImageRecord[]> {
  return invoke<RemoteImageRecord[]>("images_list");
}

export function cleanupRemoteImages(): Promise<number> {
  return invoke<number>("images_cleanup");
}

export function getLabelRules(): Promise<string[]> {
  return invoke<string[]>("label_rules_get");
}

export function setLabelRules(labels: string[]): Promise<void> {
  return invoke<void>("label_rules_set", { labels });
}

export function getSetting(key: string): Promise<string | null> {
  return invoke<string | null>("settings_get", { key });
}

export function setSetting(key: string, value: string): Promise<void> {
  return invoke<void>("settings_set", { key, value });
}

export interface ActorProfile {
  did: string;
  handle: string;
  displayName?: string | null;
  description?: string | null;
  avatar?: string | null;
}

export function getActorProfile(actor: string): Promise<ActorProfile> {
  return invoke<ActorProfile>("actors_get_profile", { actor });
}

export function getActorProfiles(actors: string[]): Promise<ActorProfile[]> {
  return invoke<ActorProfile[]>("actors_get_profiles", { actors });
}

export interface BskyPost {
  uri: string;
  cid: string;
  text: string;
  created_at: string;
}

export function getRecentPosts(actor: string, limit = 10): Promise<BskyPost[]> {
  return invoke<BskyPost[]>("actors_recent_posts", { actor, limit });
}

export function listMutedActors(): Promise<MutedActor[]> {
  return invoke<MutedActor[]>("mutes_list");
}

export function addMutedActor(did: string, handle: string | null): Promise<void> {
  return invoke<void>("mutes_add", { did, handle });
}

export function removeMutedActor(did: string): Promise<void> {
  return invoke<void>("mutes_remove", { did });
}

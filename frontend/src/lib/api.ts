import { invoke } from "@tauri-apps/api/core";
import type {
  AccountSummary,
  ActorSearchResult,
  DocumentFilter,
  DocumentRecord,
  DraftInput,
  DraftRecord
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
  return invoke<void>("documents_set_read", { uri, isRead });
}

export function setBookmark(uri: string, isBookmarked: boolean): Promise<string | null> {
  return invoke<string | null>("documents_set_bookmark", { uri, isBookmarked });
}

export function setScrollPosition(uri: string, position: number): Promise<void> {
  return invoke<void>("documents_set_scroll", { uri, position });
}

export function syncActor(handleOrDid: string): Promise<number> {
  return invoke<number>("documents_sync_actor", { handleOrDid });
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

export function discoverSearch(query: string, limit = 30): Promise<number> {
  return invoke<number>("discover_search", { query, limit });
}

export function loginAppPassword(handle: string, password: string): Promise<AccountSummary> {
  return invoke<AccountSummary>("auth_login_app_password", { handle, password });
}

export function loginOAuth(handle: string): Promise<AccountSummary> {
  return invoke<AccountSummary>("auth_login_oauth", { handle });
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

export interface PublishDocumentInput {
  title: string;
  slug?: string | null;
  body_markdown: string;
  tags: string[];
  site_uri?: string | null;
}

export interface PublishDocumentResult {
  uri: string;
  cid: string;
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

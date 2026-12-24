import { i18n } from "#lib/i18n.svelte";
import {
  deliveryPublications,
  isMochottModePublication,
  isStandardPublication,
  normalizePublicationUrl,
  PDS_ONLY_PUBLICATION_NAME,
  PDS_ONLY_SITE_URL,
  PDS_ONLY_URI,
  publicationLabel
} from "#lib/publication";
import { createCachedImageLoader } from "#lib/image-loader";
import {
  parseTagsJson,
  readMirrorPref,
  toLocalDatetimeInput,
  writeMirrorPref
} from "#lib/write-utils";
import {
  createPublication,
  deleteDraft,
  deleteRemoteDocument,
  formatError,
  getDocument,
  getMochottMirror,
  listDocuments,
  listDrafts,
  listDraftVersions,
  listPublications,
  publishDocument,
  restoreDraftVersion,
  saveDraft,
  syncActor,
  updateDocument,
  uploadCover,
  uploadImage
} from "#lib/api";
import type { PublicationRecord } from "#lib/api";
import type { AccountSummary, DocumentRecord, DraftRecord, DraftVersion } from "#lib/types";

export class WriteState {
  drafts = $state<DraftRecord[]>([]);
  publishedDocs = $state<DocumentRecord[]>([]);
  publications = $state<PublicationRecord[]>([]);
  selectedPublicationUri = $state<string>("all");
  publishPublicationUri = $state<string>("");
  accounts = $state<AccountSummary[]>([]);
  selectedId = $state<string | null>(null);
  editingRemoteUri = $state<string | null>(null);
  coverImageUrl = $state<string | null>(null);
  coverBlob = $state<unknown | null>(null);
  coverPreviewUrl = $state<string | null>(null);
  coverAssetUrl = $state<string | null>(null);
  coverAssetLoading = $state(false);
  coverAssetError = $state(false);
  coverRemoving = $state(false);
  uploadingCover = $state(false);
  mirrorMochott = $state<boolean>(readMirrorPref());
  mirrorMochottUri = $state<string | null>(null);
  publicationDialogOpen = $state(false);
  description = $state("");
  scheduledAt = $state("");
  readOnlyReason = $state<string | null>(null);
  title = $state("");
  slug = $state("");
  tags = $state<string[]>([]);
  tagInput = $state("");
  body = $state("");
  mode = $state<"block" | "edit" | "preview">("block");
  saving = $state(false);
  publishing = $state(false);
  statusMessage = $state<string | null>(null);
  statusIsError = $state(false);
  versions = $state<DraftVersion[]>([]);
  historyOpen = $state(false);
  checklistOpen = $state(false);
  writingSeconds = $state(0);
  cachedCoverImageUrl = createCachedImageLoader();

  activeAccountDid = $derived(
    (this.accounts.find((a) => a.is_active) ?? this.accounts[0])?.did ?? "local"
  );

  filteredPublishedDocs = $derived(
    this.selectedPublicationUri === "all"
      ? this.publishedDocs
      : this.selectedPublicationUri === PDS_ONLY_URI
        ? this.publishedDocs.filter(
            (d) => d.site_ref.startsWith("http://") || d.site_ref.startsWith("https://")
          )
        : this.publishedDocs.filter((d) => d.site_ref === this.selectedPublicationUri)
  );

  targetPublications = $derived(deliveryPublications(this.publications));
  selectedPublicationIsMochott = $derived.by(() => {
    const pub = this.targetPublications.find((p) => p.uri === this.publishPublicationUri);
    return pub ? isMochottModePublication(pub) : false;
  });

  allTags = $derived(
    Array.from(
      new Set([...this.tags, this.tagInput.trim()].map((t) => t.trim()).filter(Boolean))
    )
  );
  isReadOnly = $derived(this.readOnlyReason !== null);
  publishPublicationLabel = $derived.by(() => {
    if (this.publishPublicationUri === PDS_ONLY_URI) return i18n.t("write.pdsOnly");
    const pub = this.targetPublications.find((p) => p.uri === this.publishPublicationUri);
    if (pub) return publicationLabel(pub);
    return this.publishPublicationUri
      ? i18n.t("write.publication")
      : i18n.t("write.selectPublication");
  });
  displayedCoverUrl = $derived(
    this.coverPreviewUrl ?? (this.coverRemoving ? null : this.coverAssetUrl)
  );
  hasCover = $derived(
    Boolean(
      this.coverPreviewUrl ||
        this.coverBlob ||
        (!this.coverRemoving && this.coverImageUrl)
    )
  );
  showCoverPlaceholder = $derived(
    !this.displayedCoverUrl &&
      !this.coverRemoving &&
      Boolean(this.coverAssetLoading || this.coverAssetError)
  );

  checklist = $derived([
    // Schedule is still an immediate publish with a custom timestamp (see scheduleNotice).
    { label: i18n.t("write.checkTitle"), ok: this.title.trim().length > 0, required: true },
    { label: i18n.t("write.checkBody"), ok: this.body.trim().length > 0, required: true },
    {
      label: i18n.t("write.checkSite"),
      ok: this.editingRemoteUri !== null || this.publishPublicationUri.length > 0,
      required: true
    },
    {
      label: i18n.t("write.checkDescription"),
      ok: this.description.trim().length > 0,
      required: false
    },
    { label: i18n.t("write.checkTags"), ok: this.allTags.length > 0, required: false },
    {
      key: "schedule",
      label: i18n.t("write.checkSchedule"),
      ok: true,
      required: false
    }
  ]);
  canPublish = $derived(
    this.checklist.filter((item) => item.required).every((item) => item.ok)
  );

  setMirrorPref = (next: boolean) => {
    this.mirrorMochott = next;
    writeMirrorPref(next);
  };

  setStatus = (message: string | null, isError = false) => {
    this.statusMessage = message;
    this.statusIsError = isError;
  };

  refreshDrafts = async () => {
    try {
      this.drafts = await listDrafts();
    } catch (err) {
      this.statusMessage = formatError(err);
    }
  };

  loadPublishedCache = async () => {
    this.publications = await listPublications(this.activeAccountDid);
    const targets = deliveryPublications(this.publications);
    const pdsOnlyPublication = this.publications.find(
      (p) =>
        isStandardPublication(p) &&
        normalizePublicationUrl(p.url) === normalizePublicationUrl(PDS_ONLY_SITE_URL)
    );
    if (this.publishPublicationUri === PDS_ONLY_URI && pdsOnlyPublication) {
      this.publishPublicationUri = pdsOnlyPublication.uri;
    } else if (!targets.some((p) => p.uri === this.publishPublicationUri)) {
      const preferred = targets.find(isStandardPublication) ?? targets[0];
      this.publishPublicationUri = preferred?.uri ?? "";
    }
    this.publishedDocs = await listDocuments({
      scope: "all",
      author_did: this.activeAccountDid,
      include_future: true,
      limit: 5000
    });
  };

  refreshPublished = async (syncRemote = false) => {
    if (this.activeAccountDid === "local") {
      this.publishedDocs = [];
      return;
    }
    try {
      await this.loadPublishedCache();
      if (syncRemote) {
        void syncActor(this.activeAccountDid)
          .then(() => this.loadPublishedCache())
          .catch((err) => {
            this.statusMessage = formatError(err);
          });
      }
    } catch (err) {
      this.statusMessage = formatError(err);
    }
  };

  resetCoverState = () => {
    if (this.coverPreviewUrl) URL.revokeObjectURL(this.coverPreviewUrl);
    this.coverBlob = null;
    this.coverPreviewUrl = null;
    this.coverRemoving = false;
  };

  startNewDraft = () => {
    this.selectedId = null;
    this.editingRemoteUri = null;
    this.mirrorMochottUri = null;
    this.coverImageUrl = null;
    this.resetCoverState();
    this.readOnlyReason = null;
    this.description = "";
    this.scheduledAt = "";
    this.title = "";
    this.slug = "";
    this.tags = [];
    this.tagInput = "";
    this.body = "";
    this.setStatus(null);
  };

  openDraft = (draft: DraftRecord) => {
    this.selectedId = draft.id;
    this.editingRemoteUri = null;
    this.coverImageUrl = null;
    this.resetCoverState();
    this.readOnlyReason = null;
    this.description = draft.description ?? "";
    this.scheduledAt = toLocalDatetimeInput(draft.scheduled_at);
    if (draft.target_site_ref) {
      this.publishPublicationUri = draft.target_site_ref;
    }
    if (draft.cover_image_json) {
      try {
        this.coverBlob = JSON.parse(draft.cover_image_json);
      } catch {
        this.coverBlob = null;
      }
    }
    this.title = draft.title;
    this.slug = draft.slug ?? "";
    this.body = draft.body_markdown;
    this.tags = parseTagsJson(draft.tags_json);
    this.tagInput = "";
    this.setStatus(null);
  };

  openPublished = async (doc: DocumentRecord) => {
    this.setStatus(i18n.t("write.loading"));
    try {
      const full = await getDocument(doc.uri);
      this.selectedId = null;
      this.editingRemoteUri = full.uri;
      this.coverImageUrl = full.cover_image_url ?? null;
      this.resetCoverState();
      this.mirrorMochottUri = await getMochottMirror(full.uri).catch(() => null);
      if (this.mirrorMochottUri) this.setMirrorPref(true);
      const isEditableContent =
        !full.content_type ||
        full.content_type === "at.markpub.markdown" ||
        full.content_type === "site.mochott.article";
      this.readOnlyReason = isEditableContent
        ? null
        : i18n.t("write.unsupportedContent", { type: full.content_type ?? "" });
      this.description = full.description ?? "";
      this.scheduledAt = "";
      if (full.site_ref.startsWith("at://")) {
        this.publishPublicationUri = full.site_ref;
      } else if (/^https?:\/\//i.test(full.site_ref)) {
        this.publishPublicationUri = PDS_ONLY_URI;
      }
      this.title = full.title;
      if (full.canonical_url) {
        try {
          const path = new URL(full.canonical_url).pathname;
          this.slug = path.split("/").filter(Boolean).at(-1) ?? "";
        } catch {
          this.slug = "";
        }
      } else {
        this.slug = "";
      }
      this.body = full.text_content ?? "";
      this.tags = parseTagsJson(full.tags_json);
      this.tagInput = "";
      this.setStatus(null);
    } catch (err) {
      this.setStatus(formatError(err), true);
    }
  };

  handleCoverFile = async (event: Event) => {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    if (!file.type.startsWith("image/")) {
      this.setStatus(i18n.t("write.selectImage"), true);
      return;
    }
    this.uploadingCover = true;
    this.setStatus(null);
    try {
      const buffer = await file.arrayBuffer();
      const blob = await uploadCover(Array.from(new Uint8Array(buffer)), file.type);
      if (this.coverPreviewUrl) URL.revokeObjectURL(this.coverPreviewUrl);
      this.coverBlob = blob;
      this.coverPreviewUrl = URL.createObjectURL(file);
      this.coverRemoving = false;
    } catch (err) {
      this.setStatus(
        i18n.t("write.coverUploadFailed", { error: formatError(err) }),
        true
      );
    } finally {
      this.uploadingCover = false;
    }
  };

  handleUploadImage = async (file: File): Promise<string> => {
    if (!file.type.startsWith("image/")) {
      this.setStatus(i18n.t("write.imageInvalid"), true);
      throw new Error("invalid image");
    }
    if (file.size > 5 * 1024 * 1024) {
      this.setStatus(i18n.t("write.imageTooLarge"), true);
      throw new Error("image too large");
    }
    try {
      const buffer = await file.arrayBuffer();
      const uploaded = await uploadImage(Array.from(new Uint8Array(buffer)), file.type);
      this.setStatus(null);
      return uploaded.url;
    } catch (err) {
      this.setStatus(
        i18n.t("write.imageUploadFailed", { error: formatError(err) }),
        true
      );
      throw err;
    }
  };

  handleRemoveCover = () => {
    if (this.coverPreviewUrl) URL.revokeObjectURL(this.coverPreviewUrl);
    this.coverBlob = null;
    this.coverPreviewUrl = null;
    this.coverRemoving = Boolean(this.coverImageUrl);
  };

  handleCoverError = () => {
    if (this.coverPreviewUrl) {
      URL.revokeObjectURL(this.coverPreviewUrl);
      this.coverPreviewUrl = null;
    }
    this.coverAssetUrl = null;
    this.coverAssetError = true;
  };

  handleSave = async () => {
    if (this.isReadOnly) return;
    this.saving = true;
    this.setStatus(null);
    try {
      const saved = await saveDraft({
        id: this.selectedId,
        account_did: this.activeAccountDid,
        target_site_ref: this.publishPublicationUri || null,
        title: this.title.trim() || i18n.t("write.untitledDraft"),
        slug: this.slug.trim() || null,
        body_markdown: this.body,
        tags_json: this.allTags.length > 0 ? JSON.stringify(this.allTags) : null,
        description: this.description.trim() || null,
        cover_image_json: this.coverBlob ? JSON.stringify(this.coverBlob) : null,
        scheduled_at: this.scheduledAt ? new Date(this.scheduledAt).toISOString() : null
      });
      this.selectedId = saved.id;
      this.title = saved.title;
      this.setStatus(i18n.t("write.draftSaved"));
      await this.refreshDrafts();
    } catch (err) {
      this.setStatus(formatError(err), true);
    } finally {
      this.saving = false;
    }
  };

  handleDelete = async () => {
    if (this.editingRemoteUri) {
      try {
        await deleteRemoteDocument(this.editingRemoteUri);
        this.startNewDraft();
        this.setStatus(i18n.t("write.deletedRemote"));
        await this.refreshPublished(true);
      } catch (err) {
        this.setStatus(i18n.t("write.deleteFailed", { error: formatError(err) }), true);
      }
      return;
    }
    if (!this.selectedId) return;
    try {
      await deleteDraft(this.selectedId);
      this.startNewDraft();
      this.setStatus(i18n.t("write.draftDeleted"));
      await this.refreshDrafts();
    } catch (err) {
      this.setStatus(formatError(err), true);
    }
  };

  handlePublicationCreated = async (created: PublicationRecord) => {
    this.publications = await listPublications(this.activeAccountDid);
    this.publishPublicationUri = created.uri;
    this.setStatus(i18n.t("write.publicationCreated"));
  };

  requestPublish = () => {
    if (this.isReadOnly) {
      this.setStatus(this.readOnlyReason ?? i18n.t("write.readOnly"), true);
      return;
    }
    const trimmedTitle = this.title.trim();
    if (!trimmedTitle || !this.body.trim()) {
      this.setStatus(i18n.t("write.titleBodyRequired"), true);
      return;
    }
    if (!this.editingRemoteUri && !this.publishPublicationUri) {
      this.setStatus(i18n.t("write.siteRequired"), true);
      return;
    }
    this.checklistOpen = true;
  };

  openHistory = async () => {
    if (!this.selectedId) return;
    try {
      this.versions = await listDraftVersions(this.selectedId);
      this.historyOpen = true;
    } catch (err) {
      this.setStatus(formatError(err), true);
    }
  };

  handleRestoreVersion = async (versionId: string) => {
    try {
      const restored = await restoreDraftVersion(versionId);
      this.openDraft(restored);
      this.historyOpen = false;
      this.setStatus(i18n.t("write.draftRestored"));
      await this.refreshDrafts();
    } catch (err) {
      this.setStatus(i18n.t("write.restoreFailed", { error: formatError(err) }), true);
    }
  };

  handleKeydown = (event: KeyboardEvent) => {
    if (!(event.metaKey || event.ctrlKey)) return;
    const key = event.key.toLowerCase();
    if (key === "s") {
      event.preventDefault();
      if (!this.isReadOnly && !this.saving) void this.handleSave();
    } else if (event.key === "Enter") {
      event.preventDefault();
      if (!this.isReadOnly && !this.publishing) this.requestPublish();
    }
  };

  ensurePdsOnlyPublication = async (): Promise<string> => {
    const existing = this.publications.find(
      (p) =>
        isStandardPublication(p) &&
        normalizePublicationUrl(p.url) === normalizePublicationUrl(PDS_ONLY_SITE_URL)
    );
    if (existing) {
      this.publishPublicationUri = existing.uri;
      return existing.uri;
    }
    const created = await createPublication({
      url: PDS_ONLY_SITE_URL,
      name: PDS_ONLY_PUBLICATION_NAME,
      description: null
    });
    this.publications = await listPublications(this.activeAccountDid);
    this.publishPublicationUri = created.uri;
    return created.uri;
  };

  handlePublish = async () => {
    this.checklistOpen = false;
    this.publishing = true;
    this.setStatus(null);
    const trimmedTitle = this.title.trim();
    try {
      const isPdsOnly = this.publishPublicationUri === PDS_ONLY_URI;
      const targetUri = isPdsOnly
        ? await this.ensurePdsOnlyPublication()
        : this.publishPublicationUri;
      const payload = {
        title: trimmedTitle,
        slug: this.slug.trim(),
        body_markdown: this.body,
        tags: this.allTags,
        site_uri: targetUri || null,
        description: this.description.trim(),
        scheduled_at: this.scheduledAt ? new Date(this.scheduledAt).toISOString() : null,
        cover_image: this.coverBlob,
        remove_cover_image: this.coverRemoving,
        mirror_mochott: !isPdsOnly && (this.selectedPublicationIsMochott || this.mirrorMochott)
      };
      if (this.editingRemoteUri) {
        const res = await updateDocument(this.editingRemoteUri, payload);
        this.mirrorMochottUri = res.mochott_uri ?? this.mirrorMochottUri;
        this.setStatus(i18n.t("write.updatedRemote", { uri: res.uri }));
        await this.refreshPublished(true);
      } else {
        const res = await publishDocument(payload);
        this.editingRemoteUri = res.uri;
        this.mirrorMochottUri = res.mochott_uri ?? null;
        this.setStatus(i18n.t("write.publishedRemote", { uri: res.uri }));
        await this.refreshPublished(true);
      }
    } catch (err) {
      const key = this.editingRemoteUri ? "write.updateFailed" : "write.publishFailed";
      this.setStatus(i18n.t(key, { error: formatError(err) }), true);
    } finally {
      this.publishing = false;
    }
  };
}

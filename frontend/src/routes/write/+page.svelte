<script lang="ts">
  import { onMount } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { renderMarkdown } from "#lib/markdown";
  import { i18n } from "#lib/i18n.svelte";
  import { cn } from "#lib/utils";
  import {
    deliveryPublications,
    isMochottModePublication,
    isStandardPublication,
    publicationLabel
  } from "#lib/publication";
  import { Badge } from "#lib/components/ui/badge";
  import { Button } from "#lib/components/ui/button";
  import { Checkbox } from "#lib/components/ui/checkbox";
  import { Input } from "#lib/components/ui/input";
  import { Separator } from "#lib/components/ui/separator";
  import { Spinner } from "#lib/components/ui/spinner";
  import * as Alert from "#lib/components/ui/alert";
  import * as AlertDialog from "#lib/components/ui/alert-dialog";
  import * as Dialog from "#lib/components/ui/dialog";
  import * as Empty from "#lib/components/ui/empty";
  import * as Field from "#lib/components/ui/field";
  import * as InputGroup from "#lib/components/ui/input-group";
  import * as Select from "#lib/components/ui/select";
  import * as Tabs from "#lib/components/ui/tabs";
  import MarkdownEditor from "#lib/components/MarkdownEditor.svelte";
  import RichEditor from "#lib/components/RichEditor.svelte";
  import ArrowLeftIcon from "@lucide/svelte/icons/arrow-left";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import SaveIcon from "@lucide/svelte/icons/save";
  import SendIcon from "@lucide/svelte/icons/send";
  import Trash2Icon from "@lucide/svelte/icons/trash-2";
  import ImageIcon from "@lucide/svelte/icons/image";
  import LoaderCircleIcon from "@lucide/svelte/icons/loader-circle";
  import {
    cacheImage,
    createPublication,
    deleteDraft,
    deleteRemoteDocument,
    formatError,
    getDocument,
    getMochottMirror,
    listAccounts,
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

  let drafts = $state<DraftRecord[]>([]);
  let publishedDocs = $state<DocumentRecord[]>([]);
  let publications = $state<PublicationRecord[]>([]);
  let selectedPublicationUri = $state<string>("all");
  let publishPublicationUri = $state<string>("");
  let accounts = $state<AccountSummary[]>([]);
  let sidebarTab = $state<"drafts" | "published">("drafts");
  let selectedId = $state<string | null>(null);
  let editingRemoteUri = $state<string | null>(null);
  let coverImageUrl = $state<string | null>(null);
  let coverBlob = $state<unknown | null>(null);
  let coverPreviewUrl = $state<string | null>(null);
  let coverAssetUrl = $state<string | null>(null);
  let coverAssetLoading = $state(false);
  let coverAssetError = $state(false);
  let coverRemoving = $state(false);
  let uploadingCover = $state(false);
  let mirrorMochott = $state<boolean>(readMirrorPref());
  let mirrorMochottUri = $state<string | null>(null);
  let publicationDialogOpen = $state(false);
  let newPublicationUrl = $state("");
  let newPublicationName = $state("");
  let newPublicationDescription = $state("");
  let creatingPublication = $state(false);
  let publicationError = $state<string | null>(null);

  function readMirrorPref(): boolean {
    if (typeof localStorage === "undefined") return false;
    return localStorage.getItem("yomi-mirror-mochott") === "1";
  }

  function setMirrorPref(next: boolean) {
    mirrorMochott = next;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("yomi-mirror-mochott", next ? "1" : "0");
    }
  }
  let description = $state("");
  let scheduledAt = $state("");
  let readOnlyReason = $state<string | null>(null);
  let title = $state("");
  let slug = $state("");
  let tags = $state<string[]>([]);
  let tagInput = $state("");
  let body = $state("");
  let mode = $state<"block" | "edit" | "preview">("block");
  let saving = $state(false);
  let publishing = $state(false);
  let statusMessage = $state<string | null>(null);
  let statusIsError = $state(false);
  let versions = $state<DraftVersion[]>([]);
  let historyOpen = $state(false);
  let checklistOpen = $state(false);
  let writingSeconds = $state(0);
  let writingGoal = $state(1000);

  const activeAccountDid = $derived(
    (accounts.find((a) => a.is_active) ?? accounts[0])?.did ?? "local"
  );

  const filteredPublishedDocs = $derived(
    selectedPublicationUri === "all"
      ? publishedDocs
      : publishedDocs.filter((d) => d.site_ref === selectedPublicationUri)
  );

  const targetPublications = $derived(deliveryPublications(publications));
  const selectedPublicationIsMochott = $derived.by(() => {
    const pub = targetPublications.find((p) => p.uri === publishPublicationUri);
    return pub ? isMochottModePublication(pub) : false;
  });

  const selectedPublicationLabel = $derived.by(() => {
    if (selectedPublicationUri === "all") return i18n.t("write.allPublications");
    const pub = targetPublications.find((p) => p.uri === selectedPublicationUri);
    return pub ? publicationLabel(pub) : i18n.t("write.publication");
  });

  const previewHtml = $derived(renderMarkdown(body));

  const charCount = $derived(body.length);
  const allTags = $derived(
    Array.from(new Set([...tags, tagInput.trim()].map((t) => t.trim()).filter(Boolean)))
  );
  const isReadOnly = $derived(readOnlyReason !== null);
  const publishPublicationLabel = $derived.by(() => {
    const pub = targetPublications.find((p) => p.uri === publishPublicationUri);
    if (pub) return publicationLabel(pub);
    return publishPublicationUri ? i18n.t("write.publication") : i18n.t("write.selectPublication");
  });
  const displayedCoverUrl = $derived(
    coverPreviewUrl ?? (coverRemoving ? null : coverAssetUrl)
  );
  const hasCover = $derived(
    Boolean(coverPreviewUrl || coverBlob || (!coverRemoving && coverImageUrl))
  );
  const showCoverPlaceholder = $derived(
    !displayedCoverUrl && !coverRemoving && Boolean(coverAssetLoading || coverAssetError)
  );

  $effect(() => {
    const url = coverImageUrl;
    coverAssetUrl = null;
    coverAssetError = false;
    coverAssetLoading = false;
    if (!url) return;
    let cancelled = false;
    coverAssetLoading = true;
    void cacheImage(url)
      .then((path) => {
        if (cancelled) return;
        coverAssetUrl = convertFileSrc(path);
      })
      .catch(() => {
        if (!cancelled) coverAssetError = true;
      })
      .finally(() => {
        if (!cancelled) coverAssetLoading = false;
      });
    return () => {
      cancelled = true;
    };
  });
  const checklist = $derived([
    // Schedule is still an immediate publish with a custom timestamp (see scheduleNotice).
    { label: i18n.t("write.checkTitle"), ok: title.trim().length > 0, required: true },
    { label: i18n.t("write.checkBody"), ok: body.trim().length > 0, required: true },
    {
      label: i18n.t("write.checkSite"),
      ok: editingRemoteUri !== null || publishPublicationUri.length > 0,
      required: true
    },
    {
      label: i18n.t("write.checkDescription"),
      ok: description.trim().length > 0,
      required: false
    },
    { label: i18n.t("write.checkTags"), ok: allTags.length > 0, required: false },
    {
      key: "schedule",
      label: i18n.t("write.checkSchedule"),
      ok: true,
      required: false
    }
  ]);
  const canPublish = $derived(
    checklist.filter((item) => item.required).every((item) => item.ok)
  );

  function setStatus(message: string | null, isError = false) {
    statusMessage = message;
    statusIsError = isError;
  }

  async function refreshDrafts() {
    try {
      drafts = await listDrafts();
    } catch (err) {
      statusMessage = formatError(err);
    }
  }

  async function loadPublishedCache() {
    publications = await listPublications(activeAccountDid);
    const targets = deliveryPublications(publications);
    if (!targets.some((p) => p.uri === publishPublicationUri)) {
      const preferred = targets.find(isStandardPublication) ?? targets[0];
      publishPublicationUri = preferred?.uri ?? "";
    }
    publishedDocs = await listDocuments({
      scope: "all",
      author_did: activeAccountDid,
      include_future: true,
      limit: 5000
    });
  }

  async function refreshPublished(syncRemote = false) {
    if (activeAccountDid === "local") {
      publishedDocs = [];
      return;
    }
    try {
      await loadPublishedCache();
      if (syncRemote) {
        void syncActor(activeAccountDid)
          .then(() => loadPublishedCache())
          .catch((err) => {
            statusMessage = formatError(err);
          });
      }
    } catch (err) {
      statusMessage = formatError(err);
    }
  }

  function resetCoverState() {
    if (coverPreviewUrl) URL.revokeObjectURL(coverPreviewUrl);
    coverBlob = null;
    coverPreviewUrl = null;
    coverRemoving = false;
  }

  function startNewDraft() {
    selectedId = null;
    editingRemoteUri = null;
    mirrorMochottUri = null;
    coverImageUrl = null;
    resetCoverState();
    readOnlyReason = null;
    description = "";
    scheduledAt = "";
    title = "";
    slug = "";
    tags = [];
    tagInput = "";
    setStatus(null);
  }

  function addTag(raw: string) {
    const next = raw.trim().replace(/^#+/, "").trim();
    if (!next) return;
    if (!tags.includes(next)) tags = [...tags, next];
  }

  function removeTag(tag: string) {
    tags = tags.filter((t) => t !== tag);
  }

  function handleTagKeydown(event: KeyboardEvent) {
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === "Enter") {
      event.preventDefault();
      addTag(tagInput);
      tagInput = "";
    } else if (event.key === "Backspace" && tagInput === "" && tags.length > 0) {
      tags = tags.slice(0, -1);
    }
  }

  function commitTagInput() {
    if (!tagInput.trim()) return;
    addTag(tagInput);
    tagInput = "";
  }

  function toLocalDatetimeInput(iso: string | null): string {
    if (!iso) return "";
    const date = new Date(iso);
    if (Number.isNaN(date.getTime())) return "";
    const offset = date.getTimezoneOffset() * 60_000;
    return new Date(date.getTime() - offset).toISOString().slice(0, 16);
  }

  function openDraft(draft: DraftRecord) {
    selectedId = draft.id;
    editingRemoteUri = null;
    coverImageUrl = null;
    resetCoverState();
    readOnlyReason = null;
    description = draft.description ?? "";
    scheduledAt = toLocalDatetimeInput(draft.scheduled_at);
    if (draft.target_site_ref) {
      publishPublicationUri = draft.target_site_ref;
    }
    if (draft.cover_image_json) {
      try {
        coverBlob = JSON.parse(draft.cover_image_json);
      } catch {
        coverBlob = null;
      }
    }
    title = draft.title;
    slug = draft.slug ?? "";
    body = draft.body_markdown;
    try {
      const parsed = draft.tags_json ? JSON.parse(draft.tags_json) : [];
      tags = Array.isArray(parsed) ? parsed.map(String).map((t) => t.trim()).filter(Boolean) : [];
    } catch {
      tags = [];
    }
    tagInput = "";
    setStatus(null);
  }

  async function openPublished(doc: DocumentRecord) {
    setStatus(i18n.t("write.loading"));
    try {
      const full = await getDocument(doc.uri);
      selectedId = null;
      editingRemoteUri = full.uri;
      coverImageUrl = full.cover_image_url ?? null;
      resetCoverState();
      mirrorMochottUri = await getMochottMirror(full.uri).catch(() => null);
      if (mirrorMochottUri) setMirrorPref(true);
      const isEditableContent =
        !full.content_type ||
        full.content_type === "at.markpub.markdown" ||
        full.content_type === "site.mochott.article";
      readOnlyReason = isEditableContent
        ? null
        : i18n.t("write.unsupportedContent", { type: full.content_type ?? "" });
      description = full.description ?? "";
      scheduledAt = "";
      if (full.site_ref.startsWith("at://")) {
        publishPublicationUri = full.site_ref;
      }
      title = full.title;
      if (full.canonical_url) {
        try {
          const path = new URL(full.canonical_url).pathname;
          slug = path.split("/").filter(Boolean).at(-1) ?? "";
        } catch {
          slug = "";
        }
      } else {
        slug = "";
      }
      body = full.text_content ?? "";
      try {
        const parsed = full.tags_json ? JSON.parse(full.tags_json) : [];
        tags = Array.isArray(parsed) ? parsed.map(String).map((t) => t.trim()).filter(Boolean) : [];
      } catch {
        tags = [];
      }
      tagInput = "";
      setStatus(null);
    } catch (err) {
      setStatus(formatError(err), true);
    }
  }

  async function handleCoverFile(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    if (!file.type.startsWith("image/")) {
      setStatus(i18n.t("write.selectImage"), true);
      return;
    }
    uploadingCover = true;
    setStatus(null);
    try {
      const buffer = await file.arrayBuffer();
      const blob = await uploadCover(Array.from(new Uint8Array(buffer)), file.type);
      if (coverPreviewUrl) URL.revokeObjectURL(coverPreviewUrl);
      coverBlob = blob;
      coverPreviewUrl = URL.createObjectURL(file);
      coverRemoving = false;
    } catch (err) {
      setStatus(
        i18n.t("write.coverUploadFailed", { error: formatError(err) }),
        true
      );
    } finally {
      uploadingCover = false;
    }
  }

  async function handleUploadImage(file: File): Promise<string> {
    if (!file.type.startsWith("image/")) {
      setStatus(i18n.t("write.imageInvalid"), true);
      throw new Error("invalid image");
    }
    if (file.size > 5 * 1024 * 1024) {
      setStatus(i18n.t("write.imageTooLarge"), true);
      throw new Error("image too large");
    }
    try {
      const buffer = await file.arrayBuffer();
      const uploaded = await uploadImage(Array.from(new Uint8Array(buffer)), file.type);
      setStatus(null);
      return uploaded.url;
    } catch (err) {
      setStatus(
        i18n.t("write.imageUploadFailed", { error: formatError(err) }),
        true
      );
      throw err;
    }
  }

  function handleRemoveCover() {
    if (coverPreviewUrl) URL.revokeObjectURL(coverPreviewUrl);
    coverBlob = null;
    coverPreviewUrl = null;
    coverRemoving = Boolean(coverImageUrl);
  }

  async function handleSave() {
    if (isReadOnly) return;
    saving = true;
    setStatus(null);
    try {
      const saved = await saveDraft({
        id: selectedId,
        account_did: activeAccountDid,
        target_site_ref: publishPublicationUri || null,
        title: title.trim() || i18n.t("write.untitledDraft"),
        slug: slug.trim() || null,
        body_markdown: body,
        tags_json: allTags.length > 0 ? JSON.stringify(allTags) : null,
        description: description.trim() || null,
        cover_image_json: coverBlob ? JSON.stringify(coverBlob) : null,
        scheduled_at: scheduledAt ? new Date(scheduledAt).toISOString() : null
      });
      selectedId = saved.id;
      title = saved.title;
      setStatus(i18n.t("write.draftSaved"));
      await refreshDrafts();
    } catch (err) {
      setStatus(formatError(err), true);
    } finally {
      saving = false;
    }
  }

  async function handleDelete() {
    if (editingRemoteUri) {
      try {
        await deleteRemoteDocument(editingRemoteUri);
        startNewDraft();
        setStatus(i18n.t("write.deletedRemote"));
        await refreshPublished(true);
      } catch (err) {
        setStatus(i18n.t("write.deleteFailed", { error: formatError(err) }), true);
      }
      return;
    }
    if (!selectedId) return;
    try {
      await deleteDraft(selectedId);
      startNewDraft();
      setStatus(i18n.t("write.draftDeleted"));
      await refreshDrafts();
    } catch (err) {
      setStatus(formatError(err), true);
    }
  }

  async function handleCreatePublication() {
    const url = newPublicationUrl.trim();
    const name = newPublicationName.trim();
    if (!name || !/^https?:\/\/\S+$/i.test(url)) {
      publicationError = i18n.t("write.publicationFormInvalid");
      return;
    }
    creatingPublication = true;
    publicationError = null;
    try {
      const created = await createPublication({
        url,
        name,
        description: newPublicationDescription.trim() || null
      });
      publications = await listPublications(activeAccountDid);
      publishPublicationUri = created.uri;
      publicationDialogOpen = false;
      newPublicationUrl = "";
      newPublicationName = "";
      newPublicationDescription = "";
      setStatus(i18n.t("write.publicationCreated"));
    } catch (err) {
      publicationError = formatError(err);
    } finally {
      creatingPublication = false;
    }
  }

  function requestPublish() {
    if (isReadOnly) {
      setStatus(readOnlyReason ?? i18n.t("write.readOnly"), true);
      return;
    }
    const trimmedTitle = title.trim();
    if (!trimmedTitle || !body.trim()) {
      setStatus(i18n.t("write.titleBodyRequired"), true);
      return;
    }
    if (!editingRemoteUri && !publishPublicationUri) {
      setStatus(i18n.t("write.siteRequired"), true);
      return;
    }
    checklistOpen = true;
  }

  async function openHistory() {
    if (!selectedId) return;
    try {
      versions = await listDraftVersions(selectedId);
      historyOpen = true;
    } catch (err) {
      setStatus(formatError(err), true);
    }
  }

  async function handleRestoreVersion(versionId: string) {
    try {
      const restored = await restoreDraftVersion(versionId);
      openDraft(restored);
      historyOpen = false;
      setStatus(i18n.t("write.draftRestored"));
      await refreshDrafts();
    } catch (err) {
      setStatus(i18n.t("write.restoreFailed", { error: formatError(err) }), true);
    }
  }

  function handleKeydown(event: KeyboardEvent) {
    if (!(event.metaKey || event.ctrlKey)) return;
    const key = event.key.toLowerCase();
    if (key === "s") {
      event.preventDefault();
      if (!isReadOnly && !saving) void handleSave();
    } else if (event.key === "Enter") {
      event.preventDefault();
      if (!isReadOnly && !publishing) requestPublish();
    }
  }

  function formatElapsed(total: number): string {
    const minutes = Math.floor(total / 60);
    const seconds = total % 60;
    return `${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
  }

  function handleGoalInput(event: Event) {
    const value = Number((event.currentTarget as HTMLInputElement).value);
    if (Number.isFinite(value) && value >= 100) {
      writingGoal = Math.round(value);
      localStorage.setItem("yomi-writing-goal", String(writingGoal));
    }
  }

  async function handlePublish() {
    checklistOpen = false;
    publishing = true;
    setStatus(null);
    const trimmedTitle = title.trim();
    try {
      const payload = {
        title: trimmedTitle,
        slug: slug.trim(),
        body_markdown: body,
        tags: allTags,
        site_uri: publishPublicationUri || null,
        description: description.trim(),
        scheduled_at: scheduledAt ? new Date(scheduledAt).toISOString() : null,
        cover_image: coverBlob,
        remove_cover_image: coverRemoving,
        mirror_mochott: selectedPublicationIsMochott || mirrorMochott
      };
      if (editingRemoteUri) {
        const res = await updateDocument(editingRemoteUri, payload);
        mirrorMochottUri = res.mochott_uri ?? mirrorMochottUri;
        setStatus(i18n.t("write.updatedRemote", { uri: res.uri }));
        await refreshPublished(true);
      } else {
        const res = await publishDocument(payload);
        editingRemoteUri = res.uri;
        mirrorMochottUri = res.mochott_uri ?? null;
        setStatus(i18n.t("write.publishedRemote", { uri: res.uri }));
        await refreshPublished(true);
      }
    } catch (err) {
      const key = editingRemoteUri ? "write.updateFailed" : "write.publishFailed";
      setStatus(i18n.t(key, { error: formatError(err) }), true);
    } finally {
      publishing = false;
    }
  }

  function formatDate(iso: string): string {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return iso;
    return d.toLocaleDateString(i18n.locale, {
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit"
    });
  }

  onMount(async () => {
    try {
      accounts = await listAccounts();
    } catch {
      accounts = [];
    }
    await Promise.all([refreshDrafts(), refreshPublished(true)]);
  });

  onMount(() => {
    const savedGoal = Number(localStorage.getItem("yomi-writing-goal"));
    if (Number.isFinite(savedGoal) && savedGoal >= 100) {
      writingGoal = savedGoal;
    }
    const timer = setInterval(() => {
      writingSeconds += 1;
    }, 1000);
    return () => clearInterval(timer);
  });
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="flex h-screen flex-col overflow-hidden bg-background text-foreground">
  <header class="flex h-16 shrink-0 items-center justify-between gap-4 border-b border-border px-6">
    <div class="flex items-center gap-3">
      <Button variant="ghost" size="sm" href="/">
        <ArrowLeftIcon data-icon="inline-start" />
        {i18n.t("action.list")}
      </Button>
      <Separator orientation="vertical" class="h-4" />
      <span class="text-sm font-medium">{i18n.t("write.heading")}</span>
    </div>

    <div class="flex items-center gap-3">
      <Tabs.Root bind:value={mode}>
        <Tabs.List>
          <Tabs.Trigger value="block">{i18n.t("write.block")}</Tabs.Trigger>
          <Tabs.Trigger value="edit">{i18n.t("write.markdown")}</Tabs.Trigger>
          <Tabs.Trigger value="preview">{i18n.t("write.preview")}</Tabs.Trigger>
        </Tabs.List>
      </Tabs.Root>

      <Button variant="outline" size="sm" onclick={startNewDraft}>
        <PlusIcon data-icon="inline-start" />
        {i18n.t("action.new")}
      </Button>

      {#if selectedId}
        <Button variant="outline" size="sm" onclick={() => void openHistory()}>
          {i18n.t("action.history")}
        </Button>
      {/if}

      {#if selectedId || editingRemoteUri}
        <Button variant="outline" size="sm" onclick={() => void handleDelete()}>
          <Trash2Icon data-icon="inline-start" />
          {i18n.t("action.delete")}
        </Button>
      {/if}

      <Button
        variant="outline"
        size="sm"
        disabled={saving || isReadOnly}
        onclick={() => void handleSave()}
      >
        {#if saving}
          <Spinner data-icon="inline-start" />
        {:else}
          <SaveIcon data-icon="inline-start" />
        {/if}
        {i18n.t("action.save")}
      </Button>

      <Button size="sm" disabled={publishing || isReadOnly} onclick={requestPublish}>
        {#if publishing}
          <Spinner data-icon="inline-start" />
        {:else}
          <SendIcon data-icon="inline-start" />
        {/if}
        {editingRemoteUri ? i18n.t("action.update") : i18n.t("action.publish")}
      </Button>
    </div>
  </header>

  <div class="flex min-h-0 flex-1 overflow-hidden">
    <!-- Draft / Published List -->
    <aside class="flex w-64 shrink-0 flex-col border-r border-border bg-card/85">
      <div class="px-4 pb-2.5 pt-4">
        <Tabs.Root
          bind:value={sidebarTab}
          onValueChange={(v) => {
            if (v === "published") void refreshPublished(true);
          }}
        >
          <Tabs.List class="grid w-full grid-cols-2">
            <Tabs.Trigger value="drafts" class="text-xs">
              {i18n.t("write.draftsTab", { count: drafts.length })}
            </Tabs.Trigger>
            <Tabs.Trigger value="published" class="text-xs">
              {i18n.t("write.publishedTab", { count: filteredPublishedDocs.length })}
            </Tabs.Trigger>
          </Tabs.List>
        </Tabs.Root>
        {#if sidebarTab === "published" && targetPublications.length > 0}
          <div class="mt-2">
            <Select.Root type="single" bind:value={selectedPublicationUri}>
              <Select.Trigger
                size="sm"
                class="w-full text-xs"
                aria-label={i18n.t("write.publicationSwitchAria")}
              >
                {selectedPublicationLabel}
              </Select.Trigger>
              <Select.Content>
                <Select.Group>
                  <Select.Item value="all" label={i18n.t("write.allPublications")}>
                    {i18n.t("write.allPublications")}
                  </Select.Item>
                  {#each targetPublications as pub (pub.uri)}
                    <Select.Item value={pub.uri} label={publicationLabel(pub)}>
                      {publicationLabel(pub)}
                    </Select.Item>
                  {/each}
                </Select.Group>
              </Select.Content>
            </Select.Root>
          </div>
        {/if}
      </div>
      <Separator />
      <div class="flex-1 overflow-y-auto">
        {#if sidebarTab === "drafts"}
          {#if drafts.length === 0}
            <Empty.Root class="border-0 p-4">
              <Empty.Header class="gap-1">
                <Empty.Description class="text-xs">
                  {i18n.t("write.noDrafts")}
                </Empty.Description>
              </Empty.Header>
            </Empty.Root>
          {:else}
            <ul class="flex flex-col divide-y divide-border">
              {#each drafts as draft (draft.id)}
                <li>
                  <button
                    type="button"
                    class={cn(
                      "group relative flex w-full flex-col gap-1 px-4 py-3 text-left transition-colors hover:bg-accent/50",
                      selectedId === draft.id && !editingRemoteUri && "bg-accent/80"
                    )}
                    onclick={() => openDraft(draft)}
                  >
                    <span
                      aria-hidden="true"
                      class={cn(
                        "absolute inset-y-2 left-0 w-[2px] rounded-r-full bg-primary transition-opacity",
                        selectedId === draft.id && !editingRemoteUri
                          ? "opacity-100"
                          : "opacity-0 group-hover:opacity-40"
                      )}
                    ></span>
                    <span class="truncate pr-2 text-sm font-medium">
                      {draft.title || i18n.t("write.untitledDraft")}
                    </span>
                    <span class="text-[11px] text-muted-foreground tabular-nums">
                      {formatDate(draft.updated_at)}
                    </span>
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        {:else if filteredPublishedDocs.length === 0}
          <Empty.Root class="border-0 p-4">
            <Empty.Header class="gap-1">
              <Empty.Description class="text-xs">
                {activeAccountDid === "local"
                  ? i18n.t("write.loginToSeePublished")
                  : i18n.t("write.noPublished")}
              </Empty.Description>
            </Empty.Header>
          </Empty.Root>
        {:else}
          <ul class="flex flex-col divide-y divide-border">
            {#each filteredPublishedDocs as doc (doc.uri)}
              <li>
                <button
                  type="button"
                  class={cn(
                    "group relative flex w-full flex-col gap-1 px-4 py-3 text-left transition-colors hover:bg-accent/50",
                    editingRemoteUri === doc.uri && "bg-accent/80"
                  )}
                  onclick={() => void openPublished(doc)}
                >
                  <span
                    aria-hidden="true"
                    class={cn(
                      "absolute inset-y-2 left-0 w-[2px] rounded-r-full bg-primary transition-opacity",
                      editingRemoteUri === doc.uri
                        ? "opacity-100"
                        : "opacity-0 group-hover:opacity-40"
                    )}
                  ></span>
                  <span class="truncate pr-2 text-sm font-medium">
                    {doc.title || i18n.t("write.untitledArticle")}
                  </span>
                  <span class="truncate text-[11px] text-muted-foreground tabular-nums">
                    {formatDate(doc.published_at)}{doc.source_domain ? ` · ${doc.source_domain}` : ""}
                  </span>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    </aside>

    <!-- Editor / Preview -->
    <main class="min-w-0 flex-1 overflow-y-auto bg-muted/25">
      <div class="flex min-h-full flex-col px-6 py-6 sm:px-8 sm:py-8">
        <div class="mx-auto flex w-full max-w-[1120px] flex-1 flex-col">
          <div class="relative flex flex-1 flex-col gap-5 rounded-2xl border border-border/80 bg-card px-5 py-7 shadow-[0_1px_0_rgba(255,255,255,0.5)_inset,0_28px_70px_-55px_rgba(54,36,22,0.55)] sm:px-12 sm:py-10">
            <span aria-hidden="true" class="pointer-events-none absolute inset-y-10 left-6 hidden w-px bg-primary/40 sm:block"></span>
        {#if displayedCoverUrl}
          <img
            src={displayedCoverUrl}
            alt={title || i18n.t("write.cover")}
            class="aspect-[1.91/1] max-h-72 w-full rounded-xl border border-border/80 object-cover"
            loading="lazy"
            onerror={() => {
              if (coverPreviewUrl) {
                URL.revokeObjectURL(coverPreviewUrl);
                coverPreviewUrl = null;
              }
              coverAssetUrl = null;
              coverAssetError = true;
            }}
          />
        {:else if showCoverPlaceholder}
          <div
            class="flex h-40 w-full flex-col items-center justify-center gap-1.5 rounded-lg border border-dashed border-border bg-muted/20 text-xs text-muted-foreground"
          >
            {#if coverAssetLoading}
              <LoaderCircleIcon class="size-5 animate-spin" />
              <span>{i18n.t("write.coverLoading")}</span>
            {:else}
              <ImageIcon class="size-5" />
              <span>{i18n.t("write.coverLoadFailed")}</span>
            {/if}
          </div>
        {/if}

        <Input
          placeholder={i18n.t("write.titlePlaceholder")}
          class="editor-title h-auto border-0 bg-transparent px-0 py-1 text-[2.15rem] leading-[1.15] tracking-[-0.025em] shadow-none placeholder:text-foreground/20 focus-visible:ring-0 disabled:opacity-80 dark:bg-transparent md:text-5xl"
          disabled={isReadOnly}
          bind:value={title}
        />

        <div class="border-y border-border/70 py-4">
          <Field.FieldGroup class="gap-4">
            <div class="flex flex-wrap items-center gap-x-3 gap-y-2.5">
              <Field.Field orientation="horizontal" class="w-auto items-center gap-2">
                <Field.FieldLabel
                  for="write-publication"
                  class="text-xs font-medium text-muted-foreground"
                >
                  {i18n.t("write.delivery")}
                </Field.FieldLabel>
                <Select.Root type="single" bind:value={publishPublicationUri}>
                  <Select.Trigger
                    id="write-publication"
                    size="sm"
                    class="h-8 w-60 max-w-full bg-background text-xs"
                    aria-label={i18n.t("write.publicationAria")}
                    disabled={isReadOnly}
                  >
                    {publishPublicationLabel}
                  </Select.Trigger>
                  <Select.Content>
                    <Select.Group>
                      {#each targetPublications as pub (pub.uri)}
                        <Select.Item value={pub.uri} label={publicationLabel(pub)}>
                          {publicationLabel(pub)}
                        </Select.Item>
                      {/each}
                    </Select.Group>
                  </Select.Content>
                </Select.Root>
              </Field.Field>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                class="h-8 px-2 text-xs text-muted-foreground hover:text-foreground"
                disabled={isReadOnly || activeAccountDid === "local"}
                onclick={() => {
                  publicationError = null;
                  publicationDialogOpen = true;
                }}
              >
                <PlusIcon data-icon="inline-start" />
                {i18n.t("write.newPublication")}
              </Button>
              {#if !selectedPublicationIsMochott}
                <Field.Field
                  orientation="horizontal"
                  class="ml-auto w-auto items-center gap-2"
                  title={i18n.t("write.mirrorMochottHint")}
                >
                  <Checkbox
                    id="write-mirror-mochott"
                    checked={mirrorMochott}
                    onCheckedChange={(checked) => setMirrorPref(checked)}
                    disabled={isReadOnly}
                  />
                  <Field.FieldLabel
                    for="write-mirror-mochott"
                    class="text-xs font-normal text-muted-foreground"
                  >
                    {i18n.t("write.mirrorMochott")}
                  </Field.FieldLabel>
                </Field.Field>
              {/if}
            </div>

            <Field.FieldGroup
              class="mt-4 grid grid-cols-1 gap-x-6 gap-y-4 sm:grid-cols-2"
            >
              <Field.Field class="min-w-0">
                <Field.FieldLabel
                  for="write-slug"
                  class="text-xs font-medium text-muted-foreground"
                >
                  {i18n.t("write.slug")}
                </Field.FieldLabel>
                <InputGroup.Root>
                  <InputGroup.Addon align="inline-start" class="pl-2 text-xs">
                    /
                  </InputGroup.Addon>
                  <InputGroup.Input
                    id="write-slug"
                    placeholder="my-first-post"
                    class="h-8 text-xs"
                    autocapitalize="none"
                    autocorrect="off"
                    spellcheck={false}
                    disabled={isReadOnly}
                    bind:value={slug}
                  />
                </InputGroup.Root>
                <Field.FieldDescription class="text-[11px] leading-relaxed">
                  {i18n.t("write.slugHint")}
                </Field.FieldDescription>
              </Field.Field>

              <Field.Field class="min-w-0">
                <Field.FieldLabel
                  for="write-schedule"
                  class="text-xs font-medium text-muted-foreground"
                >
                  {i18n.t("write.schedule")}
                </Field.FieldLabel>
                <Input
                  id="write-schedule"
                  type="datetime-local"
                  class="h-8 w-full bg-background text-xs"
                  disabled={isReadOnly}
                  bind:value={scheduledAt}
                />
                {#if scheduledAt}
                  <Field.FieldDescription class="text-[11px]">
                    {i18n.t("write.scheduleNotice")}
                  </Field.FieldDescription>
                {/if}
              </Field.Field>

              <Field.Field class="min-w-0">
                <Field.FieldLabel
                  for="write-tags"
                  class="text-xs font-medium text-muted-foreground"
                >
                  {i18n.t("write.tags")}
                </Field.FieldLabel>
                <InputGroup.Root class="h-auto min-h-8 flex-wrap gap-1.5 py-1">
                  {#each tags as tag (tag)}
                    <Badge
                      variant="secondary"
                      class="rounded-full bg-muted/60 px-2.5 py-0.5 text-[11px] font-normal"
                    >
                      {tag}
                      <button
                        type="button"
                        class="rounded leading-none text-muted-foreground transition-colors hover:text-destructive disabled:opacity-50"
                        aria-label={i18n.t("write.removeTag")}
                        title={i18n.t("write.removeTag")}
                        disabled={isReadOnly}
                        onclick={() => removeTag(tag)}
                      >×</button>
                    </Badge>
                  {/each}
                  <InputGroup.Input
                    id="write-tags"
                    class="h-auto min-w-24 flex-1 py-0.5 text-xs"
                    placeholder={i18n.t("write.tagsPlaceholder")}
                    disabled={isReadOnly}
                    bind:value={tagInput}
                    onkeydown={handleTagKeydown}
                    onblur={commitTagInput}
                  />
                </InputGroup.Root>
              </Field.Field>

              <Field.Field class="min-w-0">
                <Field.FieldLabel
                  for="write-description"
                  class="text-xs font-medium text-muted-foreground"
                >
                  {i18n.t("write.description")}
                </Field.FieldLabel>
                <Input
                  id="write-description"
                  class="h-8 w-full bg-background text-xs"
                  disabled={isReadOnly}
                  bind:value={description}
                />
              </Field.Field>

              <Field.Field class="min-w-0 sm:col-span-2">
                <Field.FieldLabel
                  for="write-cover-file"
                  class="text-xs font-medium text-muted-foreground"
                >
                  {i18n.t("write.cover")}
                </Field.FieldLabel>
                <div class="flex flex-wrap items-center gap-2">
                  <Button
                    type="button"
                    variant="outline"
                    class="h-8 flex-1 text-xs"
                    disabled={uploadingCover || isReadOnly}
                    onclick={() =>
                      document.getElementById("write-cover-file")?.click()}
                  >
                    {#if uploadingCover}
                      <Spinner data-icon="inline-start" />
                    {:else}
                      <ImageIcon data-icon="inline-start" />
                    {/if}
                    {i18n.t("write.chooseCover")}
                  </Button>
                  <input
                    id="write-cover-file"
                    type="file"
                    accept="image/*"
                    class="hidden"
                    disabled={uploadingCover || isReadOnly}
                    onchange={handleCoverFile}
                  />
                  {#if hasCover}
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      class="h-8 text-xs text-muted-foreground hover:text-foreground"
                      disabled={isReadOnly}
                      onclick={handleRemoveCover}
                    >
                      {i18n.t("write.removeCover")}
                    </Button>
                  {/if}
                </div>
              </Field.Field>
            </Field.FieldGroup>
          </Field.FieldGroup>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 text-[11px] text-muted-foreground tabular-nums">
          <div class="flex flex-wrap items-center gap-x-4 gap-y-1.5">
            <span>{i18n.t("write.writingTime", { time: formatElapsed(writingSeconds) })}</span>
            <Field.Field orientation="horizontal" class="w-auto items-center gap-1.5">
              <Field.FieldLabel
                for="write-word-goal"
                class="text-[11px] font-normal text-muted-foreground"
              >
                {i18n.t("write.wordGoal")}
              </Field.FieldLabel>
              <Input
                id="write-word-goal"
                type="number"
                min="100"
                step="100"
                class="h-6 w-20 bg-background px-2 text-[11px]"
                value={writingGoal}
                disabled={isReadOnly}
                oninput={handleGoalInput}
              />
            </Field.Field>
          </div>
          <span>{i18n.t("write.charGoal", { count: charCount, goal: writingGoal })}</span>
        </div>

        {#if readOnlyReason}
          <Alert.Root class="px-3 py-2">
            <Alert.Description class="text-xs text-muted-foreground">
              {readOnlyReason}
            </Alert.Description>
          </Alert.Root>
        {/if}

        {#if statusMessage}
          <Alert.Root
            variant={statusIsError ? "destructive" : "default"}
            class="px-3 py-2"
          >
            <Alert.Description class="text-xs">
              {statusMessage}
            </Alert.Description>
          </Alert.Root>
        {/if}

        <Separator class="opacity-60" />

        {#if isReadOnly}
          <div class="prose-yomi min-h-[420px] flex-1 py-2">
            {@html previewHtml}
          </div>
        {:else if mode === "edit"}
          <div class="min-h-[420px] flex-1">
            <MarkdownEditor bind:value={body} onUploadImage={handleUploadImage} />
          </div>
        {:else if mode === "block"}
          <div class="min-h-[420px] flex-1">
            <RichEditor
              value={body}
              onChange={(next) => (body = next)}
              onUploadImage={handleUploadImage}
            />
          </div>
        {:else}
          <div class="prose-yomi min-h-[420px] flex-1 py-2">
            {@html previewHtml}
          </div>
        {/if}
          </div>
        </div>
      </div>
    </main>
  </div>
</div>

<AlertDialog.Root bind:open={checklistOpen}>
  <AlertDialog.Content>
    <AlertDialog.Header>
      <AlertDialog.Title>
        {editingRemoteUri ? i18n.t("write.confirmUpdate") : i18n.t("write.confirmPublish")}
      </AlertDialog.Title>
      <AlertDialog.Description>
        {i18n.t("write.confirmDescription")}
      </AlertDialog.Description>
    </AlertDialog.Header>
    <ul class="flex flex-col gap-2 py-2 text-sm">
      {#each checklist as item (item.label)}
        <li class="flex flex-col gap-0.5">
          <div class="flex items-center gap-2">
            <span class={item.ok ? "text-primary" : item.required ? "text-destructive" : "text-muted-foreground"}>
              {item.ok ? "✓" : item.required ? "✗" : "–"}
            </span>
            <span class={item.ok ? "" : item.required ? "text-destructive" : "text-muted-foreground"}>
              {item.label}{item.required ? "" : i18n.t("write.optional")}
            </span>
          </div>
          {#if item.key === "schedule" && scheduledAt}
            <span class="pl-5 text-xs text-muted-foreground">{i18n.t("write.scheduleNotice")}</span>
          {/if}
        </li>
      {/each}
    </ul>
    <AlertDialog.Footer>
      <AlertDialog.Cancel>{i18n.t("bookmark.cancel")}</AlertDialog.Cancel>
      <AlertDialog.Action disabled={!canPublish || publishing} onclick={() => void handlePublish()}>
        {editingRemoteUri ? i18n.t("write.actionUpdate") : i18n.t("write.actionPublish")}
      </AlertDialog.Action>
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>

<Dialog.Root bind:open={publicationDialogOpen}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>{i18n.t("write.newPublication")}</Dialog.Title>
      <Dialog.Description>{i18n.t("write.newPublicationHint")}</Dialog.Description>
    </Dialog.Header>
    <Field.FieldGroup class="gap-4 py-2">
      <Field.Field data-invalid={publicationError !== null}>
        <Field.FieldLabel
          for="new-publication-url"
          class="text-xs font-medium text-muted-foreground"
        >
          {i18n.t("write.publicationUrl")}
        </Field.FieldLabel>
        <Input
          id="new-publication-url"
          placeholder="https://example.com"
          aria-invalid={publicationError !== null}
          bind:value={newPublicationUrl}
          disabled={creatingPublication}
        />
      </Field.Field>
      <Field.Field data-invalid={publicationError !== null}>
        <Field.FieldLabel
          for="new-publication-name"
          class="text-xs font-medium text-muted-foreground"
        >
          {i18n.t("write.publicationName")}
        </Field.FieldLabel>
        <Input
          id="new-publication-name"
          aria-invalid={publicationError !== null}
          bind:value={newPublicationName}
          disabled={creatingPublication}
        />
      </Field.Field>
      <Field.Field>
        <Field.FieldLabel
          for="new-publication-description"
          class="text-xs font-medium text-muted-foreground"
        >
          {i18n.t("write.publicationDescription")}
        </Field.FieldLabel>
        <Input
          id="new-publication-description"
          bind:value={newPublicationDescription}
          disabled={creatingPublication}
        />
      </Field.Field>
      {#if publicationError}
        <Field.FieldError class="text-xs">{publicationError}</Field.FieldError>
      {/if}
    </Field.FieldGroup>
    <Dialog.Footer>
      <Button
        type="button"
        variant="outline"
        disabled={creatingPublication}
        onclick={() => (publicationDialogOpen = false)}
      >
        {i18n.t("bookmark.cancel")}
      </Button>
      <Button
        type="button"
        disabled={creatingPublication}
        onclick={() => void handleCreatePublication()}
      >
        {#if creatingPublication}
          <Spinner data-icon="inline-start" />
        {/if}
        {i18n.t("write.createPublication")}
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={historyOpen}>
  <Dialog.Content class="max-h-[80vh] overflow-y-auto sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>{i18n.t("write.historyTitle")}</Dialog.Title>
      <Dialog.Description>{i18n.t("write.historyDescription")}</Dialog.Description>
    </Dialog.Header>
    {#if versions.length === 0}
      <Empty.Root class="border-0 p-4">
        <Empty.Header class="gap-1">
          <Empty.Description class="text-xs">
            {i18n.t("write.historyEmpty")}
          </Empty.Description>
        </Empty.Header>
      </Empty.Root>
    {:else}
      <ul class="flex max-h-80 flex-col divide-y divide-border overflow-y-auto">
        {#each versions as version (version.id)}
          <li class="flex items-center justify-between gap-3 py-2">
            <div class="flex min-w-0 flex-col">
              <span class="truncate text-sm font-medium">
                {version.title || i18n.t("write.untitledDraft")}
              </span>
              <span class="text-[11px] text-muted-foreground tabular-nums">
                {formatDate(version.created_at)} · {i18n.t("common.chars", { count: version.body_markdown.length })}
              </span>
            </div>
            <Button
              type="button"
              variant="outline"
              size="sm"
              class="h-7 shrink-0 px-2.5 text-xs"
              onclick={() => void handleRestoreVersion(version.id)}
            >
              {i18n.t("write.restore")}
            </Button>
          </li>
        {/each}
      </ul>
    {/if}
    <Dialog.Footer>
      <Button type="button" variant="outline" onclick={() => (historyOpen = false)}>{i18n.t("action.close")}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

<script lang="ts">
  import { onMount } from "svelte";
  import { listAccounts } from "#lib/api";
  import { WriteState } from "#lib/write-state.svelte";
  import DraftSidebar from "#lib/components/write/DraftSidebar.svelte";
  import EditorForm from "#lib/components/write/EditorForm.svelte";
  import EditorHeader from "#lib/components/write/EditorHeader.svelte";
  import HistoryDialog from "#lib/components/write/HistoryDialog.svelte";
  import PublicationDialog from "#lib/components/write/PublicationDialog.svelte";
  import PublishChecklistDialog from "#lib/components/write/PublishChecklistDialog.svelte";

  const write = new WriteState();

  $effect(() => {
    const url = write.coverImageUrl;
    write.coverAssetUrl = null;
    write.coverAssetError = false;
    write.coverAssetLoading = false;
    if (!url) return;
    let cancelled = false;
    write.coverAssetLoading = true;
    void write
      .cachedCoverImageUrl(url)
      .then((src) => {
        if (cancelled) return;
        write.coverAssetUrl = src;
      })
      .catch(() => {
        if (!cancelled) write.coverAssetError = true;
      })
      .finally(() => {
        if (!cancelled) write.coverAssetLoading = false;
      });
    return () => {
      cancelled = true;
    };
  });

  onMount(async () => {
    try {
      write.accounts = await listAccounts();
    } catch {
      write.accounts = [];
    }
    await Promise.all([write.refreshDrafts(), write.refreshPublished(true)]);
  });

  onMount(() => {
    const timer = setInterval(() => {
      write.writingSeconds += 1;
    }, 1000);
    return () => clearInterval(timer);
  });
</script>

<svelte:window onkeydown={write.handleKeydown} />

<div class="flex h-screen flex-col overflow-hidden bg-background text-foreground">
  <EditorHeader
    bind:mode={write.mode}
    selectedId={write.selectedId}
    editingRemoteUri={write.editingRemoteUri}
    saving={write.saving}
    publishing={write.publishing}
    isReadOnly={write.isReadOnly}
    onNew={write.startNewDraft}
    onHistory={write.openHistory}
    onDelete={write.handleDelete}
    onSave={write.handleSave}
    onPublish={write.requestPublish}
  />

  <div class="flex min-h-0 flex-1 overflow-hidden">
    <DraftSidebar
      drafts={write.drafts}
      publishedDocs={write.filteredPublishedDocs}
      publications={write.publications}
      bind:selectedPublicationUri={write.selectedPublicationUri}
      selectedId={write.selectedId}
      editingRemoteUri={write.editingRemoteUri}
      activeAccountDid={write.activeAccountDid}
      onRefreshPublished={write.refreshPublished}
      onOpenDraft={write.openDraft}
      onOpenPublished={write.openPublished}
    />
    <EditorForm
      bind:mode={write.mode}
      bind:body={write.body}
      bind:title={write.title}
      bind:slug={write.slug}
      bind:scheduledAt={write.scheduledAt}
      bind:tags={write.tags}
      bind:tagInput={write.tagInput}
      bind:description={write.description}
      bind:publishPublicationUri={write.publishPublicationUri}
      targetPublications={write.targetPublications}
      selectedPublicationIsMochott={write.selectedPublicationIsMochott}
      publishPublicationLabel={write.publishPublicationLabel}
      mirrorMochott={write.mirrorMochott}
      isReadOnly={write.isReadOnly}
      activeAccountDid={write.activeAccountDid}
      displayedCoverUrl={write.displayedCoverUrl}
      showCoverPlaceholder={write.showCoverPlaceholder}
      coverAssetLoading={write.coverAssetLoading}
      hasCover={write.hasCover}
      uploadingCover={write.uploadingCover}
      writingSeconds={write.writingSeconds}
      readOnlyReason={write.readOnlyReason}
      statusMessage={write.statusMessage}
      statusIsError={write.statusIsError}
      onMirrorChange={write.setMirrorPref}
      onNewPublication={() => (write.publicationDialogOpen = true)}
      onCoverFile={write.handleCoverFile}
      onRemoveCover={write.handleRemoveCover}
      onCoverError={write.handleCoverError}
      onUploadImage={write.handleUploadImage}
    />
  </div>
</div>

<PublishChecklistDialog
  bind:open={write.checklistOpen}
  editingRemoteUri={write.editingRemoteUri}
  checklist={write.checklist}
  canPublish={write.canPublish}
  publishing={write.publishing}
  scheduledAt={write.scheduledAt}
  onPublish={write.handlePublish}
/>

<PublicationDialog
  bind:open={write.publicationDialogOpen}
  accountDid={write.activeAccountDid}
  onCreated={write.handlePublicationCreated}
/>

<HistoryDialog
  bind:open={write.historyOpen}
  versions={write.versions}
  onRestore={write.handleRestoreVersion}
/>

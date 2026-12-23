<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import * as AlertDialog from "#lib/components/ui/alert-dialog";
  import { i18n } from "#lib/i18n.svelte";
  import { formatError, getDocument } from "#lib/api";
  import { ReaderState } from "#lib/reader-state.svelte";
  import AccountDialog from "#lib/components/reader/AccountDialog.svelte";
  import LibraryView from "#lib/components/reader/LibraryView.svelte";
  import ReaderView from "#lib/components/reader/ReaderView.svelte";
  import SettingsDialog from "#lib/components/reader/SettingsDialog.svelte";
  import ShortcutsDialog from "#lib/components/reader/ShortcutsDialog.svelte";
  import SyncDialog from "#lib/components/reader/SyncDialog.svelte";

  const reader = new ReaderState();

  $effect(() => {
    const url = reader.selectedDoc?.cover_image_url;
    if (!url) {
      reader.coverSrc = null;
      return;
    }
    let cancelled = false;
    reader.coverSrc = url;
    void reader.cachedImageUrl(url).then((src) => {
      if (!cancelled) reader.coverSrc = src;
    });
    return () => {
      cancelled = true;
    };
  });

  $effect(() => {
    const key = reader.selectedDoc?.uri;
    const syncedAt = reader.selectedDoc?.synced_at;
    const hasBody = Boolean(
      reader.selectedDoc?.extracted_html || reader.selectedDoc?.text_content
    );
    if (!key || !hasBody) return;
    void syncedAt;
    void reader.syncReaderImagesAndFind();
  });

  $effect(() => {
    const docKey = reader.selectedDoc?.uri;
    reader.readerFindQuery;
    if (!docKey) return;
    void tick().then(() => reader.runApplyReaderFind());
  });

  // Automatically extract external article bodies once per document when the record has no body.
  $effect(() => {
    const doc = reader.selectedDoc;
    if (!doc || reader.extractingReader) return;
    if (doc.extracted_html || doc.text_content) return;
    if (!doc.canonical_url) return;
    if (reader.autoExtractAttempted.has(doc.uri)) return;
    reader.autoExtractAttempted.add(doc.uri);
    void reader.handleFetchReader(true);
  });

  onMount(() => {
    const timer = setInterval(() => {
      if (reader.activeAccount && !document.hidden) {
        void reader.syncSubscriptionsAndRefresh();
      }
    }, 5 * 60 * 1000);
    void reader.registerMenuEvents();
    return () => clearInterval(timer);
  });

  onDestroy(() => {
    for (const unlisten of reader.menuUnlisteners) unlisten();
    reader.menuUnlisteners = [];
  });

  onMount(async () => {
    void reader.refreshList();
    void reader.loadHiddenLabels();
    void reader.refreshAccounts().then(() => {
      if (reader.activeAccount) void reader.syncSubscriptionsAndRefresh();
    });
    const params = new URLSearchParams(window.location.search);
    const openUri = params.get("open");
    if (openUri) {
      try {
        const doc = await getDocument(openUri);
        await reader.openDoc(doc);
      } catch (err) {
        reader.errorMessage = formatError(err);
      }
    }
  });
</script>

<svelte:window onkeydown={reader.handleKeydown} />

<div class="flex h-screen flex-col overflow-hidden bg-background text-foreground">
  {#if reader.selectedDoc}
    <ReaderView
      doc={reader.selectedDoc}
      selectedLabels={reader.selectedLabels}
      selectedHiddenByLabel={reader.selectedHiddenByLabel}
      coverSrc={reader.coverSrc}
      readerToc={reader.readerToc}
      extractError={reader.extractError}
      extractingReader={reader.extractingReader}
      bind:readerFindQuery={reader.readerFindQuery}
      readerFindCount={reader.readerFindCount}
      readerFindIndex={reader.readerFindIndex}
      bind:scrollProgress={reader.scrollProgress}
      bind:readerRevealed={reader.readerRevealed}
      bind:readerPane={reader.readerPane}
      renderBody={reader.renderBody}
      onBack={reader.backToList}
      onToggleRead={reader.toggleRead}
      onBookmarkClick={reader.handleBookmarkClick}
      onFetchReader={reader.handleFetchReader}
      onFindInput={reader.runApplyReaderFind}
      onFindStep={reader.stepReaderFind}
      onTagClick={reader.handleTagClick}
      onScroll={reader.handleScroll}
    />
  {:else}
    <LibraryView
      bind:activeTab={reader.activeTab}
      bind:langFilter={reader.langFilter}
      bind:searchQuery={reader.searchQuery}
      visibleDocuments={reader.visibleDocuments}
      documentsCount={reader.documents.length}
      loading={reader.loading}
      loadingMore={reader.loadingMore}
      hasMore={reader.hasMore}
      errorMessage={reader.errorMessage}
      discoverNotice={reader.discoverNotice}
      searchNotice={reader.searchNotice}
      fetchingDiscover={reader.fetchingDiscover}
      activeAccount={reader.activeAccount}
      onRefresh={reader.refreshList}
      onFetchDiscover={reader.handleFetchDiscover}
      onRandom={reader.handleRandom}
      onOpenDoc={reader.openDoc}
      onLoadMore={reader.loadMore}
      onOpenSettings={reader.openSettingsDialog}
      onOpenSync={() => (reader.syncDialogOpen = true)}
      onOpenAccount={() => (reader.accountDialogOpen = true)}
    />
  {/if}
</div>

<AlertDialog.Root bind:open={reader.confirmRemoveBookmarkOpen}>
  <AlertDialog.Content>
    <AlertDialog.Header>
      <AlertDialog.Title>{i18n.t("bookmark.removeTitle")}</AlertDialog.Title>
      <AlertDialog.Description>
        {i18n.t("bookmark.removeDescription", { title: reader.selectedDoc?.title ?? "" })}
      </AlertDialog.Description>
    </AlertDialog.Header>
    <AlertDialog.Footer>
      <AlertDialog.Cancel>{i18n.t("bookmark.cancel")}</AlertDialog.Cancel>
      <AlertDialog.Action onclick={reader.confirmRemoveBookmark}>{i18n.t("bookmark.removeConfirm")}</AlertDialog.Action>
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>

<AccountDialog
  bind:open={reader.accountDialogOpen}
  accounts={reader.accounts}
  onSignedIn={reader.handleSignedIn}
  onSwitched={reader.handleSwitched}
  onLoggedOut={reader.handleLoggedOut}
/>

<SyncDialog bind:open={reader.syncDialogOpen} onSynced={reader.refreshList} />

<SettingsDialog
  bind:open={reader.settingsDialogOpen}
  hiddenLabels={reader.hiddenLabels}
  labelRulesStatus={reader.labelRulesStatus}
  mutedActors={reader.mutedActors}
  onHiddenLabelsChange={reader.updateHiddenLabels}
  onUnmute={reader.handleUnmute}
  onImported={reader.refreshList}
/>

<ShortcutsDialog bind:open={reader.shortcutsOpen} />

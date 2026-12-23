<script lang="ts">
  import { onMount } from "svelte";
  import { marked } from "marked";
  import DOMPurify from "dompurify";
  import { cn } from "$lib/utils";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Separator } from "$lib/components/ui/separator";
  import * as Select from "$lib/components/ui/select";
  import * as Tabs from "$lib/components/ui/tabs";
  import MarkdownEditor from "$lib/components/MarkdownEditor.svelte";
  import RichEditor from "$lib/components/RichEditor.svelte";
  import ArrowLeftIcon from "@lucide/svelte/icons/arrow-left";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import SaveIcon from "@lucide/svelte/icons/save";
  import SendIcon from "@lucide/svelte/icons/send";
  import Trash2Icon from "@lucide/svelte/icons/trash-2";
  import {
    deleteDraft,
    deleteRemoteDocument,
    formatError,
    getDocument,
    listAccounts,
    listDocuments,
    listDrafts,
    listPublications,
    publishDocument,
    saveDraft,
    syncActor,
    updateDocument
  } from "$lib/api";
  import type { PublicationRecord } from "$lib/api";
  import type { AccountSummary, DocumentRecord, DraftRecord } from "$lib/types";

  let drafts = $state<DraftRecord[]>([]);
  let publishedDocs = $state<DocumentRecord[]>([]);
  let publications = $state<PublicationRecord[]>([]);
  let selectedPublicationUri = $state<string>("all");
  let accounts = $state<AccountSummary[]>([]);
  let sidebarTab = $state<"drafts" | "published">("drafts");
  let selectedId = $state<string | null>(null);
  let editingRemoteUri = $state<string | null>(null);
  let coverImageUrl = $state<string | null>(null);
  let title = $state("");
  let slug = $state("");
  let tagsInput = $state("");
  let body = $state("");
  let mode = $state<"block" | "edit" | "preview">("block");
  let saving = $state(false);
  let publishing = $state(false);
  let statusMessage = $state<string | null>(null);

  const activeAccountDid = $derived(
    (accounts.find((a) => a.is_active) ?? accounts[0])?.did ?? "local"
  );

  const filteredPublishedDocs = $derived(
    selectedPublicationUri === "all"
      ? publishedDocs
      : publishedDocs.filter((d) => d.site_ref === selectedPublicationUri)
  );

  const selectedPublicationLabel = $derived(
    selectedPublicationUri === "all"
      ? "すべての Publication"
      : (publications.find((p) => p.uri === selectedPublicationUri)?.name ?? "Publication")
  );

  const previewHtml = $derived(
    DOMPurify.sanitize(marked.parse(body, { async: false, breaks: true }))
  );

  const charCount = $derived(body.length);

  async function refreshDrafts() {
    try {
      drafts = await listDrafts();
    } catch (err) {
      statusMessage = formatError(err);
    }
  }

  async function refreshPublished(syncRemote = false) {
    if (activeAccountDid === "local") {
      publishedDocs = [];
      return;
    }
    try {
      if (syncRemote) {
        await syncActor(activeAccountDid);
      }
      publications = await listPublications(activeAccountDid);
      publishedDocs = await listDocuments({
        scope: "all",
        author_did: activeAccountDid,
        include_future: true,
        limit: 200
      });
    } catch (err) {
      statusMessage = formatError(err);
    }
  }

  function startNewDraft() {
    selectedId = null;
    editingRemoteUri = null;
    coverImageUrl = null;
    title = "";
    slug = "";
    tagsInput = "";
    body = "";
    statusMessage = null;
  }

  function openDraft(draft: DraftRecord) {
    selectedId = draft.id;
    editingRemoteUri = null;
    coverImageUrl = null;
    title = draft.title;
    slug = draft.slug ?? "";
    body = draft.body_markdown;
    try {
      const parsed = draft.tags_json ? JSON.parse(draft.tags_json) : [];
      tagsInput = Array.isArray(parsed) ? parsed.join(", ") : "";
    } catch {
      tagsInput = "";
    }
    statusMessage = null;
  }

  async function openPublished(doc: DocumentRecord) {
    statusMessage = "読み込み中...";
    try {
      const full = await getDocument(doc.uri);
      selectedId = null;
      editingRemoteUri = full.uri;
      coverImageUrl = full.cover_image_url ?? null;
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
        tagsInput = Array.isArray(parsed) ? parsed.join(", ") : "";
      } catch {
        tagsInput = "";
      }
      statusMessage = null;
    } catch (err) {
      statusMessage = formatError(err);
    }
  }

  async function handleSave() {
    saving = true;
    statusMessage = null;
    try {
      const tags = tagsInput
        .split(",")
        .map((t) => t.trim())
        .filter(Boolean);
      const saved = await saveDraft({
        id: selectedId,
        account_did: activeAccountDid,
        title: title.trim() || "無題の下書き",
        slug: slug.trim() || null,
        body_markdown: body,
        tags_json: tags.length > 0 ? JSON.stringify(tags) : null
      });
      selectedId = saved.id;
      title = saved.title;
      statusMessage = "下書きを保存しました";
      await refreshDrafts();
    } catch (err) {
      statusMessage = formatError(err);
    } finally {
      saving = false;
    }
  }

  async function handleDelete() {
    if (editingRemoteUri) {
      try {
        await deleteRemoteDocument(editingRemoteUri);
        startNewDraft();
        statusMessage = "PDS から記事を削除しました";
        await refreshPublished();
      } catch (err) {
        statusMessage = `削除に失敗しました: ${formatError(err)}`;
      }
      return;
    }
    if (!selectedId) return;
    try {
      await deleteDraft(selectedId);
      startNewDraft();
      statusMessage = "下書きを削除しました";
      await refreshDrafts();
    } catch (err) {
      statusMessage = formatError(err);
    }
  }

  async function handlePublish() {
    const trimmedTitle = title.trim();
    if (!trimmedTitle || !body.trim()) {
      statusMessage = "タイトルと本文を入力してください";
      return;
    }
    publishing = true;
    statusMessage = null;
    try {
      const tags = tagsInput
        .split(",")
        .map((t) => t.trim())
        .filter(Boolean);
      const payload = {
        title: trimmedTitle,
        slug: slug.trim() || null,
        body_markdown: body,
        tags,
        site_uri: selectedPublicationUri === "all" ? null : selectedPublicationUri
      };
      if (editingRemoteUri) {
        const res = await updateDocument(editingRemoteUri, payload);
        statusMessage = `PDS の記事を更新しました: ${res.uri}`;
        await refreshPublished();
      } else {
        const res = await publishDocument(payload);
        editingRemoteUri = res.uri;
        statusMessage = `PDS に公開しました: ${res.uri}`;
        await refreshPublished();
      }
    } catch (err) {
      statusMessage = `${editingRemoteUri ? "更新" : "公開"}に失敗しました: ${formatError(err)}`;
    } finally {
      publishing = false;
    }
  }

  function formatDate(iso: string): string {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return iso;
    return d.toLocaleDateString("ja-JP", {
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
</script>

<div class="flex h-screen flex-col overflow-hidden bg-background text-foreground">
  <header class="flex h-16 shrink-0 items-center justify-between gap-4 border-b border-border px-6">
    <div class="flex items-center gap-3">
      <Button variant="ghost" size="sm" href="/">
        <ArrowLeftIcon data-icon="inline-start" />
        一覧
      </Button>
      <Separator orientation="vertical" class="h-4" />
      <span class="text-sm font-medium tracking-tight">下書きエディタ</span>
    </div>

    <div class="flex items-center gap-3">
      <Tabs.Root bind:value={mode}>
        <Tabs.List>
          <Tabs.Trigger value="block">ブロック</Tabs.Trigger>
          <Tabs.Trigger value="edit">Markdown</Tabs.Trigger>
          <Tabs.Trigger value="preview">プレビュー</Tabs.Trigger>
        </Tabs.List>
      </Tabs.Root>

      <Button variant="outline" size="sm" onclick={startNewDraft}>
        <PlusIcon data-icon="inline-start" />
        新規
      </Button>

      {#if selectedId || editingRemoteUri}
        <Button variant="outline" size="sm" onclick={() => void handleDelete()}>
          <Trash2Icon data-icon="inline-start" />
          削除
        </Button>
      {/if}

      <Button variant="outline" size="sm" disabled={saving} onclick={() => void handleSave()}>
        <SaveIcon data-icon="inline-start" />
        {saving ? "保存中..." : "保存"}
      </Button>

      <Button size="sm" disabled={publishing} onclick={() => void handlePublish()}>
        <SendIcon data-icon="inline-start" />
        {publishing ? (editingRemoteUri ? "更新中..." : "公開中...") : (editingRemoteUri ? "更新" : "公開")}
      </Button>
    </div>
  </header>

  <div class="flex min-h-0 flex-1 overflow-hidden">
    <!-- Draft / Published List -->
    <aside class="flex w-64 shrink-0 flex-col border-r border-border bg-card">
      <div class="px-3 py-2.5">
        <Tabs.Root
          bind:value={sidebarTab}
          onValueChange={(v) => {
            if (v === "published") void refreshPublished(true);
          }}
        >
          <Tabs.List class="grid w-full grid-cols-2">
            <Tabs.Trigger value="drafts" class="text-xs">下書き ({drafts.length})</Tabs.Trigger>
            <Tabs.Trigger value="published" class="text-xs">公開済み ({filteredPublishedDocs.length})</Tabs.Trigger>
          </Tabs.List>
        </Tabs.Root>
        {#if sidebarTab === "published" && publications.length > 0}
          <div class="mt-2">
            <Select.Root type="single" bind:value={selectedPublicationUri}>
              <Select.Trigger size="sm" class="w-full text-xs" aria-label="Publication 切り替え">
                {selectedPublicationLabel}
              </Select.Trigger>
              <Select.Content>
                <Select.Group>
                  <Select.Item value="all" label="すべての Publication">
                    すべての Publication
                  </Select.Item>
                  {#each publications as pub (pub.uri)}
                    <Select.Item value={pub.uri} label={pub.name}>
                      {pub.name}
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
            <p class="p-4 text-xs text-muted-foreground">まだ下書きがありません</p>
          {:else}
            <ul class="flex flex-col divide-y divide-border">
              {#each drafts as draft (draft.id)}
                <li>
                  <button
                    type="button"
                    class={cn(
                      "flex w-full flex-col gap-1 px-4 py-3 text-left transition-colors hover:bg-accent/60",
                      selectedId === draft.id && !editingRemoteUri && "bg-accent"
                    )}
                    onclick={() => openDraft(draft)}
                  >
                    <span class="truncate text-sm font-medium">
                      {draft.title || "無題の下書き"}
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
          <p class="p-4 text-xs text-muted-foreground">
            {activeAccountDid === "local"
              ? "ログインすると公開済み記事が表示されます"
              : "公開済みの記事がありません"}
          </p>
        {:else}
          <ul class="flex flex-col divide-y divide-border">
            {#each filteredPublishedDocs as doc (doc.uri)}
              <li>
                <button
                  type="button"
                  class={cn(
                    "flex w-full flex-col gap-1 px-4 py-3 text-left transition-colors hover:bg-accent/60",
                    editingRemoteUri === doc.uri && "bg-accent"
                  )}
                  onclick={() => void openPublished(doc)}
                >
                  <span class="truncate text-sm font-medium">
                    {doc.title || "無題の記事"}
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
    <main class="flex min-w-0 flex-1 flex-col overflow-y-auto">
      <div class="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-4 px-10 py-8">
        {#if coverImageUrl}
          <img
            src={coverImageUrl}
            alt={title}
            class="aspect-[1.91/1] w-full rounded-lg object-cover"
            loading="lazy"
          />
        {/if}

        <Input
          placeholder="記事タイトルを入力…"
          class="h-auto border-0 bg-transparent px-0 py-1 text-4xl font-bold tracking-tight shadow-none placeholder:text-muted-foreground/50 focus-visible:ring-0 md:text-4xl"
          bind:value={title}
        />

        <div class="flex flex-wrap items-center gap-2">
          <Input
            placeholder="スラッグ (例: my-first-post)"
            class="h-8 max-w-xs text-xs"
            autocapitalize="none"
            autocorrect="off"
            spellcheck={false}
            bind:value={slug}
          />
          <Input
            placeholder="タグ (カンマ区切り)"
            class="h-8 max-w-xs text-xs"
            bind:value={tagsInput}
          />
          <span class="ml-auto text-xs text-muted-foreground tabular-nums">
            {charCount} 文字
          </span>
        </div>

        {#if statusMessage}
          <p
            class={cn(
              "text-xs",
              statusMessage.includes("失敗") ? "text-destructive" : "text-muted-foreground"
            )}
          >
            {statusMessage}
          </p>
        {/if}

        <Separator />

        {#if mode === "edit"}
          <div class="min-h-[420px] flex-1">
            <MarkdownEditor bind:value={body} />
          </div>
        {:else if mode === "block"}
          <div class="min-h-[420px] flex-1">
            <RichEditor value={body} onChange={(next) => (body = next)} />
          </div>
        {:else}
          <div class="prose-yomi min-h-[420px] flex-1 py-2">
            {@html previewHtml}
          </div>
        {/if}
      </div>
    </main>
  </div>
</div>

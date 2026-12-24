<script lang="ts">
  import { onMount } from "svelte";
  import { renderMarkdown } from "#lib/markdown";
  import { i18n } from "#lib/i18n.svelte";
  import { PDS_ONLY_URI, publicationLabel } from "#lib/publication";
  import { formatElapsed } from "#lib/write-utils";
  import { Badge } from "#lib/components/ui/badge";
  import { Button } from "#lib/components/ui/button";
  import { Checkbox } from "#lib/components/ui/checkbox";
  import { Input } from "#lib/components/ui/input";
  import { Separator } from "#lib/components/ui/separator";
  import { Spinner } from "#lib/components/ui/spinner";
  import * as Alert from "#lib/components/ui/alert";
  import * as Field from "#lib/components/ui/field";
  import * as InputGroup from "#lib/components/ui/input-group";
  import * as Select from "#lib/components/ui/select";
  import MarkdownEditor from "#lib/components/MarkdownEditor.svelte";
  import RichEditor from "#lib/components/RichEditor.svelte";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import ImageIcon from "@lucide/svelte/icons/image";
  import LoaderCircleIcon from "@lucide/svelte/icons/loader-circle";
  import type { PublicationRecord } from "#lib/api";

  let {
    mode = $bindable(),
    body = $bindable(),
    title = $bindable(),
    slug = $bindable(),
    scheduledAt = $bindable(),
    tags = $bindable(),
    tagInput = $bindable(),
    description = $bindable(),
    publishPublicationUri = $bindable(),
    targetPublications,
    selectedPublicationIsMochott,
    publishPublicationLabel,
    mirrorMochott,
    isReadOnly,
    activeAccountDid,
    displayedCoverUrl,
    showCoverPlaceholder,
    coverAssetLoading,
    hasCover,
    uploadingCover,
    writingSeconds,
    readOnlyReason,
    statusMessage,
    statusIsError,
    onMirrorChange,
    onNewPublication,
    onCoverFile,
    onRemoveCover,
    onCoverError,
    onUploadImage
  }: {
    mode: "block" | "edit" | "preview";
    body: string;
    title: string;
    slug: string;
    scheduledAt: string;
    tags: string[];
    tagInput: string;
    description: string;
    publishPublicationUri: string;
    targetPublications: PublicationRecord[];
    selectedPublicationIsMochott: boolean;
    publishPublicationLabel: string;
    mirrorMochott: boolean;
    isReadOnly: boolean;
    activeAccountDid: string;
    displayedCoverUrl: string | null;
    showCoverPlaceholder: boolean;
    coverAssetLoading: boolean;
    hasCover: boolean;
    uploadingCover: boolean;
    writingSeconds: number;
    readOnlyReason: string | null;
    statusMessage: string | null;
    statusIsError: boolean;
    onMirrorChange: (next: boolean) => void;
    onNewPublication: () => void;
    onCoverFile: (event: Event) => void | Promise<void>;
    onRemoveCover: () => void;
    onCoverError: () => void;
    onUploadImage: (file: File) => Promise<string>;
  } = $props();

  let writingGoal = $state(1000);

  const previewHtml = $derived(renderMarkdown(body));
  const charCount = $derived(body.length);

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

  function handleGoalInput(event: Event) {
    const value = Number((event.currentTarget as HTMLInputElement).value);
    if (Number.isFinite(value) && value >= 100) {
      writingGoal = Math.round(value);
      localStorage.setItem("yomi-writing-goal", String(writingGoal));
    }
  }

  onMount(() => {
    const savedGoal = Number(localStorage.getItem("yomi-writing-goal"));
    if (Number.isFinite(savedGoal) && savedGoal >= 100) {
      writingGoal = savedGoal;
    }
  });
</script>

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
            onerror={onCoverError}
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
                onclick={onNewPublication}
              >
                <PlusIcon data-icon="inline-start" />
                {i18n.t("write.newPublication")}
              </Button>
              {#if !selectedPublicationIsMochott && publishPublicationUri !== PDS_ONLY_URI}
                <Field.Field
                  orientation="horizontal"
                  class="ml-auto w-auto items-center gap-2"
                  title={i18n.t("write.mirrorMochottHint")}
                >
                  <Checkbox
                    id="write-mirror-mochott"
                    checked={mirrorMochott}
                    onCheckedChange={(checked) => onMirrorChange(checked)}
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
                  <span class="block">{i18n.t("write.slugHint")}</span>
                  <span class="block">{i18n.t("write.slugHintEmpty")}</span>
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
                    onchange={onCoverFile}
                  />
                  {#if hasCover}
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      class="h-8 text-xs text-muted-foreground hover:text-foreground"
                      disabled={isReadOnly}
                      onclick={onRemoveCover}
                    >
                      {i18n.t("write.removeCover")}
                    </Button>
                  {/if}
                </div>
              </Field.Field>
            </Field.FieldGroup>
          </Field.FieldGroup>
        </div>

        <div class="sticky top-0 z-10 -mx-5 flex flex-wrap items-center justify-between gap-x-4 gap-y-2 border-y border-border/70 bg-card/95 px-5 py-2 text-[11px] text-reader-meta tabular-nums backdrop-blur-sm sm:-mx-12 sm:px-12">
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
                class="h-6 w-20 bg-background px-2 text-[11px] [appearance:textfield] [&::-webkit-inner-spin-button]:appearance-none [&::-webkit-outer-spin-button]:appearance-none"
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
            <MarkdownEditor bind:value={body} onUploadImage={onUploadImage} />
          </div>
        {:else if mode === "block"}
          <div class="min-h-[420px] flex-1">
            <RichEditor
              value={body}
              onChange={(next) => (body = next)}
              onUploadImage={onUploadImage}
            />
          </div>
        {:else if !body.trim()}
          <div class="flex min-h-[420px] flex-1 items-center justify-center">
            <p class="text-sm text-muted-foreground">{i18n.t("write.previewEmpty")}</p>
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

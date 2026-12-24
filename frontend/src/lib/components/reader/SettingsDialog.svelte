<script lang="ts">
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { Button } from "#lib/components/ui/button";
  import { Input } from "#lib/components/ui/input";
  import { Spinner } from "#lib/components/ui/spinner";
  import { Switch } from "#lib/components/ui/switch";
  import { Slider } from "#lib/components/ui/slider";
  import * as Dialog from "#lib/components/ui/dialog";
  import * as Field from "#lib/components/ui/field";
  import * as Select from "#lib/components/ui/select";
  import * as Tabs from "#lib/components/ui/tabs";
  import * as ToggleGroup from "#lib/components/ui/toggle-group";
  import { i18n, LOCALE_OPTIONS, type Locale } from "#lib/i18n.svelte";
  import { backgroundStore } from "#lib/background.svelte";
  import {
    ACCENT_OPTIONS,
    FONT_OPTIONS,
    LABEL_MODE_OPTIONS,
    themeStore,
    type LabelMode,
    type ReadingFont,
    type ThemeMode
  } from "#lib/theme.svelte";
  import { cleanupRemoteImages, exportData, formatError, importData } from "#lib/api";
  import { YOMI_LINKS } from "#lib/site-links";
  import type { MutedActor } from "#lib/types";

  const SENSITIVE_LABEL_OPTIONS = [
    "nsfw",
    "porn",
    "adult",
    "sensitive",
    "spoiler",
    "graphic-media",
    "gore",
    "violence"
  ];

  let {
    open = $bindable(),
    hiddenLabels,
    labelRulesStatus,
    mutedActors,
    onHiddenLabelsChange,
    onUnmute,
    onImported
  }: {
    open: boolean;
    hiddenLabels: string[];
    labelRulesStatus: string | null;
    mutedActors: MutedActor[];
    onHiddenLabelsChange: (next: string[]) => void | Promise<void>;
    onUnmute: (did: string) => void | Promise<void>;
    onImported?: () => void | Promise<void>;
  } = $props();

  let activeTab = $state("appearance");
  let transferSource = $state("markdown");
  let transferPath = $state("");
  let transferStatus = $state<string | null>(null);
  let transferring = $state(false);
  let imageCleanupBusy = $state(false);
  let imageCleanupStatus = $state<string | null>(null);

  async function handleExport(format: "zip" | "json") {
    transferring = true;
    transferStatus = null;
    try {
      const path = await exportData(format);
      transferStatus = i18n.t("status.exported", { path });
    } catch (err) {
      transferStatus = i18n.t("status.exportFailed", { error: formatError(err) });
    } finally {
      transferring = false;
    }
  }

  async function handlePickImportFile() {
    try {
      if (transferSource === "whitewind") return;
      const selected = await openDialog({
        multiple: false,
        directory: transferSource === "markdown",
        filters:
          transferSource === "markdown"
            ? undefined
            : [{ name: "Feed XML", extensions: ["xml", "rss", "atom"] }]
      });
      if (typeof selected === "string") {
        transferPath = selected;
      }
    } catch (err) {
      transferStatus = i18n.t("status.importFailed", { error: formatError(err) });
    }
  }

  async function handleImport() {
    const path = transferPath.trim();
    if (!path) return;
    transferring = true;
    transferStatus = null;
    try {
      const count = await importData(transferSource, path);
      transferStatus = i18n.t("status.imported", { count });
      transferPath = "";
      await onImported?.();
    } catch (err) {
      transferStatus = i18n.t("status.importFailed", { error: formatError(err) });
    } finally {
      transferring = false;
    }
  }

  async function handleCleanupImages() {
    imageCleanupBusy = true;
    imageCleanupStatus = null;
    try {
      const count = await cleanupRemoteImages();
      imageCleanupStatus = i18n.t("settings.imageCleanupResult", { count });
    } catch (err) {
      imageCleanupStatus = i18n.t("settings.imageCleanupFailed", { error: formatError(err) });
    } finally {
      imageCleanupBusy = false;
    }
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="flex max-h-[85vh] flex-col overflow-hidden sm:max-w-xl">
    <Dialog.Header>
      <Dialog.Title>{i18n.t("settings.title")}</Dialog.Title>
      <Dialog.Description>{i18n.t("settings.description")}</Dialog.Description>
    </Dialog.Header>

    <Tabs.Root bind:value={activeTab} class="flex min-h-0 w-full min-w-0 flex-1 flex-col gap-3">
      <Tabs.List class="grid w-full shrink-0 grid-cols-4">
        <Tabs.Trigger value="appearance">{i18n.t("settings.tabAppearance")}</Tabs.Trigger>
        <Tabs.Trigger value="content">{i18n.t("settings.tabContent")}</Tabs.Trigger>
        <Tabs.Trigger value="data">{i18n.t("settings.tabData")}</Tabs.Trigger>
        <Tabs.Trigger value="about">{i18n.t("settings.tabAbout")}</Tabs.Trigger>
      </Tabs.List>

      <Tabs.Content value="appearance" class="min-h-0 w-full min-w-0 flex-1 overflow-x-hidden overflow-y-auto pr-1">
        <div class="flex min-w-0 w-full flex-col gap-5 py-2">
      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.theme")}</span>
        <Tabs.Root
          value={themeStore.mode}
          onValueChange={(v) => themeStore.set(v as ThemeMode)}
        >
          <Tabs.List class="grid w-full grid-cols-3">
            <Tabs.Trigger value="system">{i18n.t("settings.system")}</Tabs.Trigger>
            <Tabs.Trigger value="light">{i18n.t("settings.light")}</Tabs.Trigger>
            <Tabs.Trigger value="dark">{i18n.t("settings.dark")}</Tabs.Trigger>
          </Tabs.List>
        </Tabs.Root>
      </div>

      <div class="flex flex-col gap-2.5">
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.accent")}</span>
          <span class="text-xs text-muted-foreground">{i18n.t(`accent.${themeStore.accent}`)}</span>
        </div>
        <div
          role="radiogroup"
          aria-label={i18n.t("settings.accentAria")}
          class="flex flex-wrap items-center gap-3 px-1 py-1"
        >
          {#each ACCENT_OPTIONS as opt (opt.value)}
            <button
              type="button"
              role="radio"
              aria-checked={themeStore.accent === opt.value}
              aria-label={i18n.t(`accent.${opt.value}`)}
              title={i18n.t(`accent.${opt.value}`)}
              class="size-7 rounded-full border border-black/10 shadow-sm transition-transform hover:scale-110 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring dark:border-white/15 {themeStore.accent ===
              opt.value
                ? 'ring-2 ring-foreground/70 ring-offset-2 ring-offset-background'
                : ''}"
              style={`background-color: var(--accent-swatch-${opt.value})`}
              onclick={() => themeStore.setAccent(opt.value)}
            ></button>
          {/each}
        </div>
      </div>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.font")}</span>
        <Select.Root
          type="single"
          value={themeStore.fontFamily}
          onValueChange={(v) => {
            if (v) themeStore.setFontFamily(v as ReadingFont);
          }}
        >
          <Select.Trigger class="w-full min-w-0" aria-label={i18n.t("settings.fontAria")}>
            {i18n.t(`font.${themeStore.fontFamily}`)}
          </Select.Trigger>
          <Select.Content>
            <Select.Group>
              {#each FONT_OPTIONS as opt (opt.value)}
                <Select.Item value={opt.value} label={i18n.t(`font.${opt.value}`)}>
                  {i18n.t(`font.${opt.value}`)}
                </Select.Item>
              {/each}
            </Select.Group>
          </Select.Content>
        </Select.Root>
      </div>

      <Field.Field>
        <div class="flex items-center justify-between">
          <Field.FieldLabel
            for="settings-font-size"
            class="text-xs font-medium text-muted-foreground"
          >
            {i18n.t("settings.fontSize")}
          </Field.FieldLabel>
          <span class="text-xs text-muted-foreground tabular-nums">
            {themeStore.fontSize}px
          </span>
        </div>
        <Slider
          id="settings-font-size"
          type="single"
          min={14}
          max={24}
          step={1}
          value={themeStore.fontSize}
          onValueChange={(value) => {
            if (typeof value === "number") {
              themeStore.setFontSize(value);
            }
          }}
          aria-label={i18n.t("settings.fontSizeAria")}
        />
      </Field.Field>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.language")}</span>
        <Select.Root
          type="single"
          value={i18n.locale}
          onValueChange={(v) => i18n.set(v as Locale)}
        >
          <Select.Trigger class="w-full min-w-0" aria-label={i18n.t("settings.languageAria")}>
            {LOCALE_OPTIONS.find((o) => o.value === i18n.locale)?.label ?? i18n.locale}
          </Select.Trigger>
          <Select.Content>
            <Select.Group>
              {#each LOCALE_OPTIONS as opt (opt.value)}
                <Select.Item value={opt.value} label={opt.label}>
                  {opt.label}
                </Select.Item>
              {/each}
            </Select.Group>
          </Select.Content>
        </Select.Root>
      </div>
        </div>
      </Tabs.Content>

      <Tabs.Content value="content" class="min-h-0 w-full min-w-0 flex-1 overflow-x-hidden overflow-y-auto pr-1">
        <div class="flex min-w-0 w-full flex-col gap-5 py-2">
      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.labels")}</span>
        <Select.Root
          type="single"
          value={themeStore.labelMode}
          onValueChange={(v) => {
            if (v) themeStore.setLabelMode(v as LabelMode);
          }}
        >
          <Select.Trigger class="w-full min-w-0" aria-label={i18n.t("settings.labelsAria")}>
            {i18n.t(`label.${themeStore.labelMode}`)}
          </Select.Trigger>
          <Select.Content>
            <Select.Group>
              {#each LABEL_MODE_OPTIONS as opt (opt.value)}
                <Select.Item value={opt.value} label={i18n.t(`label.${opt.value}`)}>
                  {i18n.t(`label.${opt.value}`)}
                </Select.Item>
              {/each}
            </Select.Group>
          </Select.Content>
        </Select.Root>
      </div>

      <Field.FieldGroup class="gap-2">
        <Field.Field>
          <Field.FieldLabel
            for="settings-hidden-labels"
            class="text-xs font-medium text-muted-foreground"
          >
            {i18n.t("settings.hiddenLabels")}
          </Field.FieldLabel>
          <Field.FieldDescription class="text-xs">
            {i18n.t("settings.hiddenLabelsDescription")}
          </Field.FieldDescription>
          <ToggleGroup.Root
            type="multiple"
            value={hiddenLabels}
            onValueChange={(next) => {
              if (Array.isArray(next)) void onHiddenLabelsChange(next.map(String));
            }}
            spacing={1}
            variant="outline"
            class="w-full min-w-0 flex-wrap"
            aria-labelledby="settings-hidden-labels"
          >
            {#each SENSITIVE_LABEL_OPTIONS as label (label)}
              <ToggleGroup.Item value={label} size="sm" class="h-7 px-2.5 text-xs">
                {label}
              </ToggleGroup.Item>
            {/each}
          </ToggleGroup.Root>
          {#if labelRulesStatus}
            <Field.FieldError class="text-xs">{labelRulesStatus}</Field.FieldError>
          {/if}
        </Field.Field>
      </Field.FieldGroup>

      <Field.FieldGroup class="gap-3">
        <Field.Field orientation="horizontal" class="justify-between">
          <Field.FieldLabel for="settings-background-sync" class="font-normal">
            {i18n.t("settings.backgroundSync")}
          </Field.FieldLabel>
          <Switch
            id="settings-background-sync"
            checked={backgroundStore.backgroundSync}
            onCheckedChange={(checked) =>
              backgroundStore.setBackgroundSync(checked)}
          />
        </Field.Field>
        <Field.Field orientation="horizontal" class="justify-between">
          <Field.FieldLabel for="settings-notify-new" class="font-normal">
            {i18n.t("settings.notifyNew")}
          </Field.FieldLabel>
          <Switch
            id="settings-notify-new"
            checked={backgroundStore.notifyNew}
            onCheckedChange={(checked) => backgroundStore.setNotifyNew(checked)}
          />
        </Field.Field>
      </Field.FieldGroup>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.muted")}</span>
        {#if mutedActors.length === 0}
          <p class="text-xs text-muted-foreground">{i18n.t("settings.mutedEmpty")}</p>
        {:else}
          <ul class="flex flex-col divide-y divide-border rounded-md border border-border">
            {#each mutedActors as actor (actor.did)}
              <li class="flex items-center justify-between gap-2 px-3 py-2">
                <span class="truncate text-xs">
                  {actor.handle ? `@${actor.handle}` : actor.did}
                </span>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  class="h-7 shrink-0 px-2 text-xs"
                  onclick={() => void onUnmute(actor.did)}
                >
                  {i18n.t("settings.unmute")}
                </Button>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
        </div>
      </Tabs.Content>

      <Tabs.Content value="data" class="min-h-0 w-full min-w-0 flex-1 overflow-x-hidden overflow-y-auto pr-1">
        <div class="flex min-w-0 w-full flex-col gap-5 py-2">
      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.images")}</span>
        <div class="flex items-center gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={imageCleanupBusy}
            onclick={() => void handleCleanupImages()}
          >
            {#if imageCleanupBusy}
              <Spinner data-icon="inline-start" />
            {/if}
            {i18n.t("settings.imageCleanup")}
          </Button>
        </div>
        {#if imageCleanupStatus}
          <p class="text-xs text-muted-foreground">{imageCleanupStatus}</p>
        {/if}
      </div>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.export")}</span>
        <div class="flex flex-wrap gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={transferring}
            onclick={() => void handleExport("zip")}
          >
            Markdown ZIP
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={transferring}
            onclick={() => void handleExport("json")}
          >
            JSON
          </Button>
        </div>
      </div>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.import")}</span>
        <div class="flex flex-wrap items-center gap-2">
          <Select.Root
            type="single"
            value={transferSource}
            onValueChange={(v) => {
              if (v) transferSource = v;
            }}
          >
            <Select.Trigger size="sm" class="w-36 text-xs" aria-label={i18n.t("settings.importSource")}>
              {transferSource}
            </Select.Trigger>
            <Select.Content>
              <Select.Group>
                <Select.Item value="markdown" label="Markdown">Markdown</Select.Item>
                <Select.Item value="wordpress" label="WordPress WXR">WordPress WXR</Select.Item>
                <Select.Item value="rss" label="RSS">RSS</Select.Item>
                <Select.Item value="atom" label="Atom">Atom</Select.Item>
                <Select.Item value="whitewind" label="WhiteWind">WhiteWind</Select.Item>
              </Select.Group>
            </Select.Content>
          </Select.Root>
          {#if transferSource !== "whitewind"}
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={transferring}
              onclick={() => void handlePickImportFile()}
            >
              {i18n.t("settings.importBrowse")}
            </Button>
          {/if}
          <Input
            placeholder={i18n.t("settings.importPlaceholder")}
            class="h-8 min-w-0 flex-1 text-xs"
            bind:value={transferPath}
          />
          <Button
            type="button"
            size="sm"
            disabled={transferring || !transferPath.trim()}
            onclick={() => void handleImport()}
          >
            {i18n.t("settings.importAction")}
          </Button>
        </div>
        {#if transferStatus}
          <p class="break-all text-xs text-muted-foreground">{transferStatus}</p>
        {/if}
      </div>
        </div>
      </Tabs.Content>

      <Tabs.Content value="about" class="min-h-0 w-full min-w-0 flex-1 overflow-x-hidden overflow-y-auto pr-1">
        <div class="flex min-w-0 w-full flex-col gap-5 py-2">
      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.about")}</span>
        <div class="flex flex-wrap gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            onclick={() => void openUrl(YOMI_LINKS.website)}
          >
            {i18n.t("settings.website")}
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onclick={() => void openUrl(YOMI_LINKS.repository)}
          >
            {i18n.t("settings.repository")}
          </Button>
        </div>
      </div>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-muted-foreground">{i18n.t("settings.support")}</span>
        <div class="flex flex-wrap gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            onclick={() => void openUrl(YOMI_LINKS.sponsors)}
          >
            GitHub Sponsors
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onclick={() => void openUrl(YOMI_LINKS.coffee)}
          >
            Buy Me a Coffee
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onclick={() => void openUrl(YOMI_LINKS.ofuse)}
          >
            OFUSE
          </Button>
        </div>
      </div>
        </div>
      </Tabs.Content>
    </Tabs.Root>

    <Dialog.Footer class="shrink-0">
      <Button type="button" variant="outline" onclick={() => (open = false)}>
        {i18n.t("action.close")}
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

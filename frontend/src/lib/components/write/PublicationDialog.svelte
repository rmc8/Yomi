<script lang="ts">
  import { Button } from "#lib/components/ui/button";
  import { Input } from "#lib/components/ui/input";
  import { Spinner } from "#lib/components/ui/spinner";
  import * as Dialog from "#lib/components/ui/dialog";
  import * as Field from "#lib/components/ui/field";
  import { i18n } from "#lib/i18n.svelte";
  import { createPublication, formatError, type PublicationRecord } from "#lib/api";

  let {
    open = $bindable(),
    accountDid,
    onCreated
  }: {
    open: boolean;
    accountDid: string;
    onCreated: (created: PublicationRecord) => void | Promise<void>;
  } = $props();

  let newPublicationUrl = $state("");
  let newPublicationName = $state("");
  let newPublicationDescription = $state("");
  let creatingPublication = $state(false);
  let publicationError = $state<string | null>(null);

  $effect(() => {
    if (open) publicationError = null;
  });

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
      await onCreated(created);
      open = false;
      newPublicationUrl = "";
      newPublicationName = "";
      newPublicationDescription = "";
    } catch (err) {
      publicationError = formatError(err);
    } finally {
      creatingPublication = false;
    }
  }
</script>

<Dialog.Root bind:open>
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
        onclick={() => (open = false)}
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

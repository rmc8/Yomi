<script lang="ts">
  import { Button } from "#lib/components/ui/button";
  import { Input } from "#lib/components/ui/input";
  import { Separator } from "#lib/components/ui/separator";
  import * as Dialog from "#lib/components/ui/dialog";
  import { cn } from "#lib/utils";
  import { i18n } from "#lib/i18n.svelte";
  import {
    formatError,
    loginAppPassword,
    loginOAuth,
    logoutAccount,
    switchAccount
  } from "#lib/api";
  import type { AccountSummary } from "#lib/types";

  let {
    open = $bindable(),
    accounts,
    onSignedIn,
    onSwitched,
    onLoggedOut
  }: {
    open: boolean;
    accounts: AccountSummary[];
    onSignedIn: () => void | Promise<void>;
    onSwitched: () => void | Promise<void>;
    onLoggedOut: () => void | Promise<void>;
  } = $props();

  let loginHandle = $state("");
  let loginPassword = $state("");
  let loggingIn = $state(false);
  let showAppPassword = $state(false);
  let authStatus = $state<string | null>(null);

  function shortDid(did: string): string {
    return did.length > 28 ? `${did.slice(0, 18)}…${did.slice(-6)}` : did;
  }

  async function handleOAuthLogin() {
    loggingIn = true;
    authStatus = i18n.t("auth.browserPending");
    try {
      const account = await loginOAuth(loginHandle.trim(), i18n.locale);
      authStatus = i18n.t("auth.loggedIn", { handle: account.handle });
      await onSignedIn();
    } catch (err) {
      authStatus = i18n.t("auth.oauthFailed", { error: formatError(err) });
    } finally {
      loggingIn = false;
    }
  }

  async function handleLogin() {
    const h = loginHandle.trim();
    const p = loginPassword.trim();
    if (!h || !p) return;
    loggingIn = true;
    authStatus = null;
    try {
      const account = await loginAppPassword(h, p);
      loginPassword = "";
      authStatus = i18n.t("auth.loggedIn", { handle: account.handle });
      await onSignedIn();
    } catch (err) {
      authStatus = i18n.t("auth.loginFailed", { error: formatError(err) });
    } finally {
      loggingIn = false;
    }
  }

  async function handleSwitchAccount(did: string) {
    try {
      await switchAccount(did);
      authStatus = i18n.t("auth.switched");
      await onSwitched();
    } catch (err) {
      authStatus = i18n.t("auth.switchFailed", { error: formatError(err) });
    }
  }

  async function handleLogout(did: string) {
    try {
      await logoutAccount(did);
      authStatus = i18n.t("auth.loggedOut");
      await onLoggedOut();
    } catch (err) {
      authStatus = i18n.t("auth.logoutFailed", { error: formatError(err) });
    }
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>{i18n.t("account.title")}</Dialog.Title>
      <Dialog.Description>
        {i18n.t("account.description")}
      </Dialog.Description>
    </Dialog.Header>

    <div class="flex flex-col gap-4">
      {#if accounts.length > 0}
        <div class="flex flex-col gap-1.5">
          {#each accounts as acc (acc.did)}
            <div
              class={cn(
                "flex items-center gap-2.5 rounded-lg border px-3 py-2",
                acc.is_active ? "border-border bg-accent/50" : "border-transparent"
              )}
            >
              <div
                class="flex size-8 shrink-0 items-center justify-center rounded-full bg-primary/10 text-xs font-medium text-primary"
              >
                {acc.handle.slice(0, 1).toUpperCase() || "Y"}
              </div>
              <div class="min-w-0 flex-1 leading-tight">
                <div class="truncate text-sm font-medium">@{acc.handle}</div>
                <div class="truncate text-xs text-muted-foreground">{shortDid(acc.did)}</div>
              </div>
              {#if acc.is_active}
                <span class="flex shrink-0 items-center gap-1.5 text-xs text-muted-foreground">
                  <span class="size-1.5 rounded-full bg-primary"></span>
                  {i18n.t("account.active")}
                </span>
              {:else}
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  onclick={() => void handleSwitchAccount(acc.did)}
                >
                  {i18n.t("account.switch")}
                </Button>
              {/if}
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onclick={() => void handleLogout(acc.did)}
              >
                {i18n.t("account.remove")}
              </Button>
            </div>
          {/each}
        </div>

        <Separator />
      {/if}

      <div class="flex flex-col gap-3">
        <Input
          placeholder={i18n.t("account.handlePlaceholder")}
          autocapitalize="none"
          autocorrect="off"
          autocomplete="off"
          spellcheck={false}
          bind:value={loginHandle}
        />
        <Button
          type="button"
          class="w-full"
          onclick={() => void handleOAuthLogin()}
        >
          {loggingIn ? i18n.t("account.oauthRetry") : i18n.t("account.oauthLogin")}
        </Button>

        <div class="flex justify-center">
          <button
            type="button"
            class="text-xs text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
            onclick={() => (showAppPassword = !showAppPassword)}
          >
            {showAppPassword ? i18n.t("account.hideAppPassword") : i18n.t("account.showAppPassword")}
          </button>
        </div>

        {#if showAppPassword}
          <form
            class="flex flex-col gap-2.5 rounded-lg border border-border bg-card p-3"
            onsubmit={(e) => {
              e.preventDefault();
              void handleLogin();
            }}
          >
            <Input
              type="password"
              placeholder="App Password (xxxx-xxxx-xxxx-xxxx)"
              bind:value={loginPassword}
            />
            <Button type="submit" variant="secondary" class="w-full" disabled={loggingIn}>
              {loggingIn ? i18n.t("account.loggingIn") : i18n.t("account.appPasswordLogin")}
            </Button>
          </form>
        {/if}

        {#if authStatus}
          <p class="text-xs text-muted-foreground">{authStatus}</p>
        {/if}
      </div>
    </div>
  </Dialog.Content>
</Dialog.Root>

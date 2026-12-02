<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { errorMessage } from "../lib/api";
  import type { CommandError } from "../lib/types";
  import { formatNumber, t, ui } from "../lib/i18n/index.svelte";
  import { describeAccess, session } from "../lib/session.svelte";
  import { overlays } from "../lib/overlays.svelte";

  let showLogin = $state(false);
  let username = $state("");
  let password = $state("");
  let loginError = $state<string | null>(null);
  /** Where to ask for AWB approval, when the login was refused for that. */
  let requestUrl = $state<string | null>(null);

  function showLoginError(err: unknown) {
    loginError = errorMessage(err);
    const e = err as CommandError;
    requestUrl = e?.kind === "notApproved" ? (e.params?.url ?? null) : null;
  }
  let loggingIn = $state(false);
  let remember = $state(false);

  const themeName = $derived(
    ui.theme === "dark" ? t("settings.themeDark") : ui.theme === "light" ? t("settings.themeLight") : t("settings.themeAuto"),
  );

  async function connect(e: SubmitEvent) {
    e.preventDefault();
    try {
      await session.connect();
    } catch {
      /* already logged */
    }
  }

  async function loginSaved() {
    loggingIn = true;
    try {
      await session.loginSaved();
      showLogin = false;
    } catch (err) {
      showLoginError(err);
      showLogin = true;
    } finally {
      loggingIn = false;
    }
  }

  async function login(e: SubmitEvent) {
    e.preventDefault();
    loggingIn = true;
    loginError = null;
    requestUrl = null;
    try {
      await session.login(username.trim(), password, remember);
      password = "";
      showLogin = false;
    } catch (err) {
      showLoginError(err);
    } finally {
      loggingIn = false;
    }
  }
</script>

<header>
  <div class="brand" title="awb-rs {__APP_VERSION__}">
    <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
      <rect x="2" y="2" width="20" height="20" rx="6" fill="var(--accent)" />
      <path d="M7 15.5 9.5 8h1l2.5 7.5M8 13h4M14 8l1.5 7.5L17 10l1 5.5" fill="none" stroke="var(--accent-text)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
    <span>awb-rs</span>
    <span class="version">{__APP_VERSION__}</span>
  </div>

  <form class="wiki" onsubmit={connect}>
    <span class="status-dot" class:on={!!session.site} title={session.site ? t("wiki.connected") : t("wiki.disconnected")}></span>
    <input type="text" bind:value={session.wiki} placeholder={t("wiki.placeholder")} spellcheck="false" aria-label={t("wiki.label")} />
    <button class="btn" type="submit" disabled={session.busy === "connecting"}>
      {session.busy === "connecting" ? t("wiki.connecting") : session.site ? t("wiki.reconnect") : t("wiki.connect")}
    </button>
    {#if session.site}
      <span class="faint site">{session.site.siteName} · {session.site.generator}</span>
    {/if}
  </form>

  <div class="spacer"></div>

  <div class="account">
    {#if session.user}
      <span class="user">
        <strong>{session.user.name}</strong>
        <span class="faint">{t("account.edits", { count: formatNumber(session.user.editCount) })}</span>
        {#if session.access?.botMode}<span class="badge accent" title={t("account.botBadgeTitle")}>{t("account.botBadge")}</span>{/if}
        {#if session.access}<span class="badge ok" title={describeAccess(session.access)}>AWB ✓</span>{/if}
      </span>
      <button class="btn ghost small" onclick={() => session.logout()}>{t("account.logout")}</button>
    {:else}
      {#if session.savedLogin}
        <button class="btn small primary" onclick={loginSaved} disabled={loggingIn} title={t("account.loginAsTitle")}>
          {loggingIn ? t("login.submitting") : t("account.loginAs", { user: session.savedLogin })}
        </button>
        <button class="btn small ghost" onclick={() => (showLogin = !showLogin)}>{t("account.otherLogin")}</button>
      {:else}
        <button class="btn small" onclick={() => (showLogin = !showLogin)} disabled={!session.wiki.trim()}>{t("account.login")}</button>
      {/if}
    {/if}
    <button class="btn ghost icon" onclick={() => ui.cycleTheme()} title={t("theme.current", { theme: themeName })} aria-label={t("theme.toggle")}>
      <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
        {#if ui.theme === "dark"}
          <path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5Z" />
        {:else if ui.theme === "light"}
          <circle cx="12" cy="12" r="4" />
          <path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
        {:else}
          <circle cx="12" cy="12" r="8.5" />
          <path d="M12 3.5a8.5 8.5 0 0 1 0 17Z" fill="currentColor" />
        {/if}
      </svg>
    </button>
    <button class="btn ghost icon" onclick={() => (overlays.settings = true)} title={t("settings.open")} aria-label={t("settings.open")}>
      <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <circle cx="12" cy="12" r="3" />
        <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1Z" />
      </svg>
    </button>
  </div>

  {#if showLogin && !session.user}
    <form class="login" onsubmit={login}>
      <p class="muted">{@html t("login.introHtml")}</p>
      <label class="field">
        <span>{t("login.username")}</span>
        <input type="text" bind:value={username} placeholder={t("login.usernamePlaceholder")} autocomplete="username" spellcheck="false" />
      </label>
      <label class="field">
        <span>{t("login.password")}</span>
        <input type="password" bind:value={password} autocomplete="current-password" />
      </label>
      <label class="check"><input type="checkbox" bind:checked={remember} /> {t("login.remember")}</label>
      {#if loginError}<p class="error">{loginError}</p>{/if}
      {#if requestUrl}
        <button type="button" class="btn small" onclick={() => openUrl(requestUrl!)}>{t("login.openRequestPage")} ↗</button>
      {/if}
      {#if session.savedLogin}
        <button type="button" class="link" onclick={() => session.forgetLogin()}>{t("login.forget")}</button>
      {/if}
      <div class="row">
        <button type="button" class="btn ghost" onclick={() => (showLogin = false)}>{t("login.cancel")}</button>
        <button type="submit" class="btn primary" disabled={loggingIn || !username || !password}>
          {loggingIn ? t("login.submitting") : t("login.submit")}
        </button>
      </div>
    </form>
  {/if}
</header>

<style>
  header {
    position: relative;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 8px 14px;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 700;
    font-size: 14px;
  }

  .version {
    font-family: var(--mono);
    font-size: 10.5px;
    font-weight: 500;
    color: var(--text-faint);
    margin-left: -3px;
  }

  .wiki {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .wiki input {
    width: 280px;
  }

  .site {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--border-strong);
    flex: none;
  }

  .status-dot.on {
    background: var(--ok);
  }

  .account {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .user {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .login {
    position: absolute;
    top: calc(100% + 6px);
    right: 14px;
    z-index: 10;
    width: 320px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    box-shadow: var(--shadow);
  }

  .login p {
    margin: 0;
  }

  .error {
    color: var(--danger);
  }

  .link {
    align-self: flex-start;
    border: 0;
    padding: 0;
    background: none;
    color: var(--accent);
    cursor: pointer;
    font-size: 12px;
  }

  .row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>

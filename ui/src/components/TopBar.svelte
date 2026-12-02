<script lang="ts">
  import { errorMessage } from "../lib/api";
  import { describeAccess, persist, session } from "../lib/session.svelte";

  let showLogin = $state(false);
  let username = $state("");
  let password = $state("");
  let loginError = $state<string | null>(null);
  let loggingIn = $state(false);

  let theme = $state<"system" | "light" | "dark">(
    (() => {
      try {
        return (localStorage.getItem("awb-rs:theme") as "light" | "dark" | "") || "system";
      } catch {
        return "system";
      }
    })(),
  );

  $effect(() => {
    if (theme === "system") document.documentElement.removeAttribute("data-theme");
    else document.documentElement.dataset.theme = theme;
    persist("theme", theme === "system" ? "" : theme);
  });

  function cycleTheme() {
    theme = theme === "system" ? "light" : theme === "light" ? "dark" : "system";
  }

  async function connect(e: SubmitEvent) {
    e.preventDefault();
    try {
      await session.connect();
    } catch {
      /* already logged */
    }
  }

  async function login(e: SubmitEvent) {
    e.preventDefault();
    loggingIn = true;
    loginError = null;
    try {
      await session.login(username.trim(), password);
      password = "";
      showLogin = false;
    } catch (err) {
      loginError = errorMessage(err);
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
    <span class="status-dot" class:on={!!session.site} title={session.site ? "Connected" : "Not connected"}></span>
    <input type="text" bind:value={session.wiki} placeholder="en.wikipedia.org or https://…/api.php" spellcheck="false" aria-label="Wiki" />
    <button class="btn" type="submit" disabled={session.busy === "connecting"}>
      {session.busy === "connecting" ? "Connecting…" : session.site ? "Reconnect" : "Connect"}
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
        <span class="faint">{session.user.editCount.toLocaleString()} edits</span>
        {#if session.access?.botMode}<span class="badge accent" title="Approved for bot mode">bot</span>{/if}
        {#if session.access}<span class="badge ok" title={describeAccess(session.access)}>AWB ✓</span>{/if}
      </span>
      <button class="btn ghost small" onclick={() => session.logout()}>Log out</button>
    {:else}
      <button class="btn small" onclick={() => (showLogin = !showLogin)} disabled={!session.wiki.trim()}>Log in</button>
    {/if}
    <button class="btn ghost icon" onclick={cycleTheme} title="Theme: {theme}" aria-label="Toggle theme">
      <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
        {#if theme === "dark"}
          <path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5Z" />
        {:else if theme === "light"}
          <circle cx="12" cy="12" r="4" />
          <path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
        {:else}
          <circle cx="12" cy="12" r="8.5" />
          <path d="M12 3.5a8.5 8.5 0 0 1 0 17Z" fill="currentColor" />
        {/if}
      </svg>
    </button>
  </div>

  {#if showLogin && !session.user}
    <form class="login" onsubmit={login}>
      <p class="muted">
        Use a <strong>bot password</strong> (Special:BotPasswords). Your password is never stored. Your account must be
        approved on the wiki's AutoWikiBrowser CheckPage.
      </p>
      <label class="field">
        <span>Username</span>
        <input type="text" bind:value={username} placeholder="User@BotName" autocomplete="username" spellcheck="false" />
      </label>
      <label class="field">
        <span>Bot password</span>
        <input type="password" bind:value={password} autocomplete="current-password" />
      </label>
      {#if loginError}<p class="error">{loginError}</p>{/if}
      <div class="row">
        <button type="button" class="btn ghost" onclick={() => (showLogin = false)}>Cancel</button>
        <button type="submit" class="btn primary" disabled={loggingIn || !username || !password}>
          {loggingIn ? "Logging in…" : "Log in"}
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

  .row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>

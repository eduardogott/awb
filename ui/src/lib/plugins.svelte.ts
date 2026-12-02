// Lua plugins: plugins/<name>.lua in the app data folder; which ones are
// enabled is remembered per computer.
import { api, errorMessage } from "./api";
import { t, ui } from "./i18n/index.svelte";
import type { Plugin } from "./types";

const DIR = "plugins";

function load(): Record<string, boolean> {
  try {
    return JSON.parse(localStorage.getItem("awb-rs:pluginsEnabled") ?? "{}");
  } catch {
    return {};
  }
}

function safeName(name: string): string {
  return (
    name
      .replace(/[^\p{L}\p{N} _-]+/gu, "-")
      .replace(/\s+/g, " ")
      .trim()
      .slice(0, 60) || "plugin"
  );
}

export const PLUGIN_TEMPLATE_PT = `-- Extensão do awb-rs (Lua 5.4, em ambiente isolado).
-- skip(texto, page): devolva um motivo para pular a página, ou nil.
-- transform(texto, page): devolva o texto novo, ou nil para não mudar.
-- page: title, namespace, categories, templates, username.
-- Ajuda: awb.find(t, re), awb.match(t, re), awb.gsub(t, re, subst[, max]), awb.log(msg).

function skip(texto, page)
  if page.namespace ~= 0 then
    return "não é um artigo"
  end
end

function transform(texto, page)
  local novo, n = awb.gsub(texto, [[\\bteh\\b]], "the")
  if n > 0 then awb.log("teh: " .. n) end
  return novo
end
`;

export const PLUGIN_TEMPLATE_EN = `-- awb-rs plugin (Lua 5.4, sandboxed).
-- skip(text, page): return a reason to skip the page, or nil.
-- transform(text, page): return the new text, or nil to leave it unchanged.
-- page: title, namespace, categories, templates, username.
-- Helpers: awb.find(t, re), awb.match(t, re), awb.gsub(t, re, repl[, max]), awb.log(msg).

function skip(text, page)
  if page.namespace ~= 0 then
    return "not an article"
  end
end

function transform(text, page)
  local new, n = awb.gsub(text, [[\\bteh\\b]], "the")
  if n > 0 then awb.log("teh: " .. n) end
  return new
end
`;

class Plugins {
  list = $state<Plugin[]>([]);
  available = $state(false);
  private enabled = load();
  private timers = new Map<string, ReturnType<typeof setTimeout>>();

  async init() {
    try {
      const files = await api.storeList(DIR);
      const out: Plugin[] = [];
      for (const f of files.filter((f) => f.endsWith(".lua"))) {
        const name = f.slice(0, -4);
        out.push({ name, enabled: this.enabled[name] ?? false, code: (await api.storeRead(`${DIR}/${f}`)) ?? "" });
      }
      this.list = out;
      this.available = true;
    } catch {
      /* not running inside the app */
    }
  }

  enabledPlugins(): Plugin[] {
    return $state.snapshot(this.list).filter((p) => p.enabled && p.code.trim());
  }

  private persistEnabled() {
    this.enabled = Object.fromEntries(this.list.map((p) => [p.name, p.enabled]));
    try {
      localStorage.setItem("awb-rs:pluginsEnabled", JSON.stringify(this.enabled));
    } catch {
      /* ignore */
    }
  }

  setEnabled(name: string, on: boolean) {
    const p = this.list.find((x) => x.name === name);
    if (p) p.enabled = on;
    this.persistEnabled();
  }

  /** Save a plugin's code (debounced per plugin). */
  updateCode(name: string, code: string) {
    const p = this.list.find((x) => x.name === name);
    if (!p) return;
    p.code = code;
    clearTimeout(this.timers.get(name));
    this.timers.set(
      name,
      setTimeout(() => {
        api.storeWrite(`${DIR}/${name}.lua`, code).catch((e) => console.error(errorMessage(e)));
      }, 400),
    );
  }

  async create(name: string): Promise<string> {
    let base = safeName(name);
    let n = 2;
    const final = () => (n > 2 ? `${base} ${n - 1}` : base);
    while (this.list.some((p) => p.name === final())) n++;
    base = final();
    const code = ui.locale === "pt" ? PLUGIN_TEMPLATE_PT : PLUGIN_TEMPLATE_EN;
    await api.storeWrite(`${DIR}/${base}.lua`, code);
    this.list = [...this.list, { name: base, enabled: false, code }];
    this.persistEnabled();
    return base;
  }

  async remove(name: string) {
    await api.storeDelete(`${DIR}/${name}.lua`);
    this.list = this.list.filter((p) => p.name !== name);
    this.persistEnabled();
  }
}

export const plugins = new Plugins();
export const pluginLabel = () => t("lua.tab");

#!/usr/bin/env node
/**
 * Publica a página de documentação (wiki/awb-rs.wiki) na wiki, com uma senha
 * de robô (Especial:BotPasswords). Mesmo esquema do AjustesPlus e do Atalaia.
 *
 * Só edita se o conteúdo mudou.
 *
 * Uso (na raiz do repositório):  npm run wiki:publish
 * Variáveis de ambiente:
 *   WIKI_BOT_USER      nome da senha de robô, ex.: "Hyperxzy@awb-rs" (obrigatório)
 *   WIKI_BOT_PASSWORD  senha de robô (obrigatório)
 *   WIKI_API           API da wiki (padrão: https://pt.wikipedia.org/w/api.php)
 *   AWB_DOC_PAGE       página da documentação (padrão: "Usuário:Hyperxzy/awb-rs")
 *   WIKI_SUMMARY       resumo da edição (padrão: "Atualização do awb-rs <versão>")
 *   DRY_RUN            "true" = só mostra o que mudaria, sem editar
 *   FORCE_DOC          "true" = substitui a página mesmo se editada na wiki
 *
 * A senha de robô precisa das permissões "Editar páginas existentes" e
 * "Criar, editar e mover páginas" (para criar a página na primeira vez).
 *
 * A página também pode ser editada na wiki por pessoas. Para não apagar essas
 * edições, ela só é substituída se a última edição foi feita por esta
 * publicação (resumo começando por "Atualização do awb-rs"); se não, é pulada
 * com um aviso, para que a mudança seja levada antes para wiki/awb-rs.wiki.
 */

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const API = process.env.WIKI_API || "https://pt.wikipedia.org/w/api.php";
const PAGES = [{ file: "wiki/awb-rs.wiki", title: process.env.AWB_DOC_PAGE || "Usuário:Hyperxzy/awb-rs", guard: true }];
const OWN_SUMMARY = /^Atualização do awb-rs\b/;
const yes = (v) => /^(1|true|sim)$/i.test(v || "");
const FORCE_DOC = yes(process.env.FORCE_DOC);
const DRY = yes(process.env.DRY_RUN);
const USER = process.env.WIKI_BOT_USER;
const PASS = process.env.WIKI_BOT_PASSWORD;
const UA = "awb-rs-publisher/1.0 (https://github.com/eduardogott/awb; User:Hyperxzy)";

const cookies = {};

function keepCookies(res) {
  const list =
    typeof res.headers.getSetCookie === "function"
      ? res.headers.getSetCookie()
      : (res.headers.get("set-cookie") || "").split(/,(?=\s*[^;=\s]+=)/);
  for (const c of list) {
    const m = /^\s*([^=;\s]+)=([^;]*)/.exec(c);
    if (m) cookies[m[1]] = m[2];
  }
}

async function api(params, post = false) {
  const body = new URLSearchParams({ format: "json", formatversion: "2", ...params });
  const res = await fetch(post ? API : `${API}?${body}`, {
    method: post ? "POST" : "GET",
    headers: {
      "User-Agent": UA,
      Cookie: Object.entries(cookies)
        .map(([k, v]) => `${k}=${v}`)
        .join("; "),
      ...(post ? { "Content-Type": "application/x-www-form-urlencoded" } : {}),
    },
    body: post ? body : undefined,
  });
  keepCookies(res);
  if (!res.ok) throw new Error(`HTTP ${res.status} em ${params.action ?? "?"}`);
  const data = await res.json();
  if (data.error) throw new Error(`${data.error.code}: ${data.error.info}`);
  return data;
}

async function login() {
  const t = await api({ action: "query", meta: "tokens", type: "login" });
  const r = await api({ action: "login", lgname: USER, lgpassword: PASS, lgtoken: t.query.tokens.logintoken }, true);
  if (r.login?.result !== "Success") throw new Error(`Falha no login: ${JSON.stringify(r.login ?? r)}`);
  console.log(`Conectado como ${r.login.lgusername}`);
}

/** Conteúdo, resumo e autor da última edição; null se a página não existe. */
async function current(title) {
  const r = await api({ action: "query", prop: "revisions", titles: title, rvprop: "content|comment|user", rvslots: "main" });
  const p = r.query.pages[0];
  if (p.missing) return null;
  const rev = p.revisions[0];
  return { text: rev.slots.main.content, comment: rev.comment || "", user: rev.user || "" };
}

async function main() {
  if (!USER || !PASS) {
    console.log("::notice::WIKI_BOT_USER/WIKI_BOT_PASSWORD não definidos; nada foi publicado.");
    return;
  }
  const version = JSON.parse(readFileSync(join(root, "package.json"), "utf8")).version;
  const summary = process.env.WIKI_SUMMARY || `Atualização do awb-rs ${version}`;

  await login();
  const token = DRY ? null : (await api({ action: "query", meta: "tokens", type: "csrf" })).query.tokens.csrftoken;
  let changed = 0;

  for (const page of PAGES) {
    const text = readFileSync(join(root, page.file), "utf8");
    const cur = await current(page.title);
    if (cur && cur.text.trimEnd() === text.trimEnd()) {
      console.log(`= ${page.title} (sem alterações)`);
      continue;
    }
    if (page.guard && cur && !FORCE_DOC && !OWN_SUMMARY.test(cur.comment)) {
      console.log(
        `::warning::${page.title} foi editada na wiki por ${cur.user} ("${cur.comment.slice(0, 80)}") e não foi substituída. ` +
          `Leve a mudança para ${page.file} e rode o workflow com "Substituir a página mesmo se editada na wiki".`,
      );
      continue;
    }
    changed++;
    if (DRY) {
      console.log(`~ ${page.title} (seria ${cur ? "atualizada" : "criada"})`);
      continue;
    }
    const r = await api(
      { action: "edit", title: page.title, text, summary, assert: "user", watchlist: "nochange", token },
      true,
    );
    if (r.edit?.result !== "Success") throw new Error(`${page.title}: ${JSON.stringify(r.edit ?? r)}`);
    console.log(`✓ ${page.title}${r.edit.nochange ? " (sem alterações)" : ` → revisão ${r.edit.newrevid}`}`);
  }
  console.log(changed ? `${changed} página(s) ${DRY ? "mudariam" : "atualizada(s)"}.` : "Tudo já estava atualizado.");
}

main().catch((e) => {
  console.error(`::error::${e.message}`);
  process.exit(1);
});

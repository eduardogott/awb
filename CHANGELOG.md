# Histórico de versões

O awb-rs segue o [versionamento semântico](https://semver.org/lang/pt-BR/), como o AjustesPlus e o Atalaia: `MAIOR.MENOR.CORREÇÃO`, no esquema `0.MENOR.CORREÇÃO` até a versão 1.0. Uma função nova sobe o MENOR; uma correção sobe a CORREÇÃO.

O número da versão fica no `Cargo.toml` (`[workspace.package]`), no `package.json` e na [página da wiki](wiki/awb-rs.wiki), e aparece ao lado do nome "awb-rs" no topo da janela. Veja como subir a versão no [README](README.md#versioning).

## 0.1.0 — 02/12/2026

Primeira versão. Inspirada no [AutoWikiBrowser](https://en.wikipedia.org/wiki/Wikipedia:AutoWikiBrowser) (AWB), mas feita do zero, em Rust, para Windows, macOS e Linux.

- **Aplicativo de desktop** (Tauri 2), com tela em três colunas: lista de páginas, revisão e regras.
- **Interface em português e em inglês**, escolhida em **Configurações** (a engrenagem no topo); no automático, segue o idioma do sistema. Também em Configurações: tema claro, escuro ou automático.
- **Entrada com senha de robô** (Especial:BotPasswords). A senha nunca é guardada.
- **Aprovação do AWB**: ao entrar, a página `Project:AutoWikiBrowser/CheckPageJSON` e a `Project:AutoWikiBrowser/Config` da wiki (na Wikipédia em português, [Wikipédia:AutoWikiBrowser/CheckPageJSON](https://pt.wikipedia.org/wiki/Wikip%C3%A9dia:AutoWikiBrowser/CheckPageJSON) e [Wikipédia:AutoWikiBrowser/Config](https://pt.wikipedia.org/wiki/Wikip%C3%A9dia:AutoWikiBrowser/Config)) são lidas, com as mesmas regras do AWB:
  - Sem CheckPage, ou com `allusersenabled`, todos podem usar.
  - Senão, só quem está em `enabledusers` ou `enabledbots`, ou é administrador.
  - Contas não aprovadas saem na hora, com o aviso de onde pedir acesso (com o nome da página na língua da wiki). Se a página existe mas não pode ser lida, a entrada é recusada.
  - O modo robô exige estar em `enabledbots` **e** ter o direito `bot`.
- **Listas de páginas**: categoria (com subcategorias, até 3 níveis), pesquisa (inclusive `insource:`), páginas afluentes, transclusões de predefinição, ligações numa página, prefixo e contribuições de um usuário. Também é possível colar títulos, `[[ligações]]` ou URLs de artigos.
- **Regras de localizar e substituir** com expressões regulares completas (via `fancy-regex`):
  - Retrovisores (`\1`, `\k<nome>`), lookahead e lookbehind.
  - Substituições no estilo do AWB/.NET: `$1`, `${nome}`, `$&` e `$$`. `$1a` é o grupo 1 seguido de "a", como no AWB.
  - Por regra: expressão regular ou texto simples, diferenciar maiúsculas, multilinha, ponto casa quebra de linha e limite de substituições por página.
  - Erros de expressão aparecem enquanto você digita. Regras inválidas são puladas, sem travar as outras.
  - Conjuntos de regras salvos sozinhos entre sessões, e importados ou exportados em JSON.
- **Prévia ao vivo**: ao editar uma regra, o diff da página aberta e a contagem de substituições de cada regra se atualizam na hora.
- **Regiões protegidas**: comentários, `<nowiki>`, `<pre>`, código (`<syntaxhighlight>`, `<source>`, `<code>`) e `<math>`/`<chem>` ficam fora do alcance das regras. Se uma regra estragar uma delas, a página é recusada, e não gravada quebrada.
- **Revisão**:
  - Diff com destaque por palavra, números de linha, linhas a mais e a menos, e variação em bytes.
  - Abas "Alterações", "Editar texto" (para corrigir à mão antes de gravar) e "Original".
  - Atalhos: `Ctrl/⌘+S` grava, `Ctrl/⌘+D` pula, `Ctrl/⌘+Enter` inicia ou pausa.
- **Pular sozinho**: páginas sem mudança, só com mudança de espaços, redirecionamentos, páginas inexistentes, ou que contenham (ou não contenham) uma expressão.
- **Resumo de edição automático**, montado com o nome das regras que atuaram, por exemplo "Corrige 'teh' (2×)".
- **Gravação segura**:
  - Espera e tenta de novo quando os servidores estão com atraso (`maxlag`).
  - Confere se a sessão continua ativa (`assert=user`) e renova o token quando expira.
  - Conflito de edição recarrega a página e reaplica as regras.
- **Barra de estado** com o que falta, gravadas, puladas, falhas, edições por minuto e o registro da sessão.

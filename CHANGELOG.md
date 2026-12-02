# Histórico de versões

O awb-rs segue o [versionamento semântico](https://semver.org/lang/pt-BR/), como o AjustesPlus e o Atalaia: `MAIOR.MENOR.CORREÇÃO`, no esquema `0.MENOR.CORREÇÃO` até a versão 1.0. Uma função nova sobe o MENOR; uma correção sobe a CORREÇÃO.

O número da versão fica no `Cargo.toml` (`[workspace.package]`), no `package.json`, no [README](README.md) e na [página da wiki](wiki/awb-rs.wiki), e aparece ao lado do nome "awb-rs" no topo da janela. Veja como subir a versão no [README](README.md#versioning).

## 0.2.0 — 02/12/2026

- **Biblioteca de regras**: cada conjunto de regras é um arquivo na pasta de dados do aplicativo, com etiquetas, busca, duplicar e apagar. **Trechos**: regras avulsas para reusar em qualquer conjunto (☆ no cartão da regra).
- **Laboratório de regex** (como o regex101): destaque das ocorrências no texto, grupos de cada ocorrência, resultado da substituição, explicação peça por peça e tempo de execução. Abre a partir de qualquer regra (⚗) e devolve o resultado para ela, ou cria uma regra nova.
- **Importar do AWB**: lê o arquivo de configurações do AutoWikiBrowser (`.xml`) e traz as regras de localizar e substituir, as opções de pular, o resumo, a edição menor, os ajustes gerais e a lista salva, com uma prévia antes de aplicar.
- **Escopo das regras**: em todo o texto, fora das predefinições, só dentro delas ou só em algumas seções (pelo título, com ou sem a introdução). Também por domínio.
- **Condições simples**: "se [título / texto / domínio / categoria / predefinição] [contém / casa com / é…] [valor]". Para casos avançados, condição em Lua.
- **Ajustes gerais**, adaptados do AjustesPlus: parâmetros duplicados, rastreadores em URLs, Google Books, `urlmorta` (pt), ligações %-codificadas, ligações, cabeçalhos, categorias duplicadas, opções de imagem, refs repetidas, espaço antes de `<ref>`, ordem das refs, `{{Múltiplos problemas}}` (pt) e espaços. Cada um liga e desliga na aba **Ajustes**; os que dependem de convenção local só valem na wiki certa. Sinalizações (como `{{Esboço}}` em artigo grande) aparecem sem mudar nada. Por padrão, uma página em que só os ajustes mudariam algo é pulada (nada de edições só cosméticas).
- **Extensões em Lua** (aba **Lua**): `skip` e `transform`, com ajudas para expressões regulares, num ambiente isolado (sem arquivos, rede ou sistema), com limite de memória e de tempo.
- **Diff lado a lado**, como opção ao linha a linha.
- **Desfazer a última gravação**, na barra de estado.
- **Modos de execução**:
  - **Simulação**: percorre a lista sem gravar nada e monta um relatório, que pode ser exportado em HTML ou CSV.
  - **Robô**: grava sozinho, com limite de edições por minuto e de edições por execução, e um botão **Parar** grande. Só existe para contas aprovadas em `enabledbots` **e** com o direito de robô.
- **Parada de emergência**: durante a execução, pausa ao chegar mensagem na sua página de discussão ou quando uma página de parada (opcional) é editada. No modo robô, confere antes de cada gravação.
- **Paleta de comandos** (`Ctrl/⌘+K`): todas as ações e a troca de conjunto de regras, com busca.
- **Atualização automática**: o aplicativo procura versões novas ao abrir e instala com um clique (versões assinadas).
- **Pular por padrão** páginas com aviso de "em uso" (`{{Em uso}}`, `{{Em edição}}`, `{{Em construção}}`…, lista editável) e páginas que excluem robôs (`{{nobots}}`, `{{bots|deny=…}}`).
- **Lembrar o login** no chaveiro do sistema (Windows, macOS ou Linux), com o botão "Entrar como…"; a senha nunca passa de volta pela interface.
- **A lista de páginas é lembrada** entre uma sessão e outra, com o estado de cada página.
- **CONTRIBUTING.md**, **CREDITOS.md** e licença MIT, como no AjustesPlus e no Atalaia.
- **Pedido de aprovação na página certa**: ao recusar uma conta, o aviso aponta para a página de pedidos da wiki ([Wikipédia:Semirrobôs/pedidos](https://pt.wikipedia.org/wiki/Wikip%C3%A9dia:Semirrob%C3%B4s/pedidos) na pt.wiki, [Wikipedia:Requests for permissions/AutoWikiBrowser](https://en.wikipedia.org/wiki/Wikipedia:Requests_for_permissions/AutoWikiBrowser) na en.wiki), e não para a lista de aprovados, com um botão para abri-la.
- **Página da wiki publicada pelo CI** (workflow *Wiki*), como no AjustesPlus e no Atalaia: só edita quando o conteúdo muda e não sobrescreve edições feitas na wiki por outras pessoas.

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

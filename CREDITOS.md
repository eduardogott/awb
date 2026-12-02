# Créditos

## AutoWikiBrowser

O awb-rs existe por causa do **[AutoWikiBrowser](https://en.wikipedia.org/wiki/Wikipedia:AutoWikiBrowser)** (AWB), o editor semiautomático mantido há quase vinte anos por uma equipe de voluntários, no [SourceForge](https://sourceforge.net/projects/autowikibrowser/).

Do AWB vêm:

- **A ideia central**: montar uma lista de páginas, aplicar regras de localizar e substituir e revisar o diff de cada página antes de gravar.
- **A aprovação pela comunidade**: a lista `Project:AutoWikiBrowser/CheckPageJSON` e a configuração `Project:AutoWikiBrowser/Config` de cada wiki, lidas com as mesmas regras do AWB (conferidas no código do `WikiFunctions/Session.cs`).
- **A sintaxe das substituições** ao estilo do .NET (`$1`, `${nome}`, `$&`), para que regras vindas do AWB continuem funcionando, e o formato do arquivo de configurações, importado pelo awb-rs.

O awb-rs foi escrito do zero, em Rust e TypeScript, sem copiar código do AWB (que é GPL).

## Outras referências

- **[AjustesPlus](https://github.com/eduardogott/AjustesPlus)**: os ajustes gerais do awb-rs são versões dos ajustes de wikitexto do AjustesPlus, reescritas em Rust.
- **[Atalaia](https://github.com/eduardogott/Atalaia)**, **[Ronda](https://github.com/eduardogott/Ronda)** e **[EADtools](https://github.com/eduardogott/EADtools)**: o modelo de versionamento, histórico de versões, documentação na wiki e publicação de aplicativos com o Tauri.
- **[Template:Bots](https://en.wikipedia.org/wiki/Template:Bots)**: as regras de exclusão `{{bots}}`/`{{nobots}}`.
- **[regex101](https://regex101.com/)** e **[RegExr](https://regexr.com/)**: inspiraram o painel de teste de expressões regulares.

## Bibliotecas

- **[Tauri](https://tauri.app/)** (MIT/Apache-2.0): o aplicativo de desktop.
- **[fancy-regex](https://github.com/fancy-regex/fancy-regex)** (MIT): expressões regulares com retrovisores e lookaround.
- **[similar](https://github.com/mitsuhiko/similar)** (Apache-2.0): os diffs.
- **[reqwest](https://github.com/seanmonstar/reqwest)** (MIT/Apache-2.0) e **[serde](https://serde.rs/)** (MIT/Apache-2.0): a comunicação com a API.
- **[keyring](https://github.com/hwchen/keyring-rs)** (MIT/Apache-2.0): o chaveiro do sistema.
- **[mlua](https://github.com/mlua-rs/mlua)** (MIT) e **[Lua](https://www.lua.org/)** (MIT): as extensões em Lua.
- **[Svelte](https://svelte.dev/)** (MIT) e **[Vite](https://vite.dev/)** (MIT): a interface.

## Licença

O código deste repositório está sob a [licença MIT](LICENSE). Os textos da documentação, inclusive a página da wiki, estão sob a CC BY-SA 4.0.

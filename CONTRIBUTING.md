# Como contribuir

Obrigado pelo interesse no awb-rs! Toda ajuda é bem-vinda: relatos de erro, sugestões, traduções, revisão de textos e código.

## Relatar um erro ou sugerir algo

- Pelo GitHub: abra uma *issue* descrevendo o que você fez, o que esperava e o que aconteceu. Diga a versão (aparece ao lado do nome "awb-rs", no topo da janela), o sistema (Windows, macOS ou Linux) e, se possível, a wiki, a página e as regras que estavam em uso. O registro da sessão (clique na última mensagem da barra de estado) ajuda muito.
- Pela wiki: deixe uma mensagem em [Usuário Discussão:Hyperxzy](https://pt.wikipedia.org/wiki/Usu%C3%A1rio_Discuss%C3%A3o:Hyperxzy).

Nunca publique senhas de robô, nem trechos do chaveiro do sistema, em issues ou capturas de tela.

## Enviar alterações

1. Instale o Rust (estável), o Node.js 22+ e as [dependências do Tauri](https://v2.tauri.app/start/prerequisites/) do seu sistema. Rode `npm install`.
2. Crie um branch a partir do `main`.
3. Rode o aplicativo com `npm run tauri dev` e teste a mudança de verdade, de preferência numa wiki de testes ([test.wikipedia.org](https://test.wikipedia.org)).
4. Antes do pull request, rode:
   ```bash
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test -p awb-core
   npm run check
   npm run version:check
   ```
5. No pull request, descreva a mudança e como testou.

## Convenções

- **O núcleo não conhece a interface.** Tudo o que não é tela (API do MediaWiki, regras, ajustes, diff, listas, Lua) fica em `crates/awb-core`, com testes. O `src-tauri` só expõe comandos finos; a interface (`ui/`) não grava arquivos nem fala com a wiki sozinha.
- **Nada é gravado sem o usuário ver**, exceto no modo robô, que só existe para contas aprovadas em `enabledbots` **e** com o direito `bot`.
- **Segurança das edições:** respeite `maxlag`, `assert=user`, conflitos de edição, `{{nobots}}`/`{{bots}}` e os avisos de "em uso". Uma regra ou ajuste que possa estragar comentários, `<nowiki>`, código ou fórmulas tem de passar pelas regiões protegidas.
- **Textos:** todo texto da interface vai em `ui/src/lib/i18n/` (`en.ts` e `pt.ts`) e é usado com `t("chave")`. Uma chave nova precisa existir nos dois idiomas — a verificação de tipos falha se faltar.
- **Ajustes gerais:** cada ajuste é uma função pura em `crates/awb-core/src/genfixes/`, com nome, descrição e testes de antes e depois. Ajustes que dependem de convenção local ficam desligados fora das wikis em que valem.
- **Idioma:** o código e os comentários estão em inglês; o histórico de versões, a documentação da wiki e estas instruções, em português.
- **Página da wiki:** edite `wiki/awb-rs.wiki` no repositório, não na wiki; o workflow *Wiki* publica a página a partir dele.
- **Versão e histórico:** toda mudança visível ganha uma entrada no [CHANGELOG.md](CHANGELOG.md). Para subir a versão, use `npm run version:bump -- X.Y.Z` (veja o [README](README.md#versioning)).

## Licença

Ao contribuir, você concorda em licenciar o código sob a [MIT](LICENSE) e os textos sob a CC BY-SA 4.0, como descrito em [CREDITOS.md](CREDITOS.md).

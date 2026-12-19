# Screen Taskbar

Widgets dentro da própria taskbar do Windows 11, no espaço vazio à esquerda:

- **chats do Orca e threads do T3 Code**: "1 esperando você · 7 rodando · 2 terminaram". Fica vermelho quando alguém espera há 10 minutos ou mais. Clicando abre um painel com cada chat (repo, há quanto tempo, última mensagem), e dá pra responder quem está te esperando ali mesmo. Clicar numa thread do T3 abre ela no app;
- **avisos do Windows** quando um chat fica te esperando, termina ou falha;
- **quantos jogadores estão online na Screen**, com o ícone do servidor;
- **CPU e RAM**. Clicando mostra os 5 programas que mais gastam;
- **música tocando** (Spotify, YouTube ou qualquer player que o Windows reconheça), com voltar, pausar e pular.

Botão direito na barra liga e desliga cada parte, os avisos e o iniciar com o Windows.

Não ocupa espaço da tela, some quando um jogo está em tela cheia e liga junto com o Windows.

Dica: desligue o botão **Widgets** (clima) em Configurações › Personalização › Barra de tarefas para liberar o espaço da esquerda.

## Instalar

Baixe o `Screen Taskbar_<versão>_x64-setup.exe` da última versão em [Releases](https://github.com/ScreenLabs/screen-taskbar/releases) e rode. O Windows pode avisar que o app não é reconhecido (ele não é assinado); clique em "Mais informações" › "Executar assim mesmo".

A partir da 0.2.0 ele se atualiza sozinho: procura versão nova ao ligar e a cada 6 horas, instala e reinicia. Quem tem a 0.1.0 precisa instalar a 0.2.0 uma vez na mão.

## Compilar

Precisa de Node 20+, Rust (toolchain `stable-msvc`) e Visual Studio Build Tools com C++.

```
npm install
npm run tauri dev
npm run tauri build
```

O instalador sai em `src-tauri/target/release/bundle/nsis/`.

Testes: `npm test` e `cargo test --manifest-path src-tauri/Cargo.toml` (os testes ao vivo de ping, Orca, T3 e música rodam com `-- --ignored`).

## Lançar uma versão

1. Suba a versão em `package.json`, `src-tauri/Cargo.toml` e `src-tauri/tauri.conf.json`.
2. Crie e envie a tag: `git tag v0.2.1 && git push origin v0.2.1`.
3. O GitHub Actions compila, assina e publica o instalador e o `latest.json`, que é de onde os apps instalados puxam a atualização.

A assinatura usa a chave privada nos secrets `TAURI_SIGNING_PRIVATE_KEY` e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` do repositório. Só a chave pública fica no código. Sem a chave privada não dá pra publicar atualização, então guarde uma cópia dela em lugar seguro.

## Configuração

`%APPDATA%\screen-taskbar\config.toml`, criado na primeira execução. O menu do botão direito altera a seção `[show]`, `notifications` e `autostart`.

```toml
screen_host = "redescreen.com"
screen_poll_secs = 30
orca_poll_secs = 3
t3_poll_secs = 3
system_poll_secs = 1
done_window_mins = 30
notifications = true
autostart = true

[show]
orca = true
t3 = true
screen = true
system = true
media = true
```

`orca_cli = "C:/caminho/orca.exe"` força o executável do Orca; sem ele, usa `ORCA_CLI_COMMAND` ou `orca` do PATH.

O T3 Code é achado sozinho em `%USERPROFILE%\.t3` (ou em `T3CODE_HOME`). O app só lê o banco local do T3 e responde pelo comando `t3`. Esse banco é interno do T3: se uma atualização mudar o formato, as threads do T3 somem da barra até o Screen Taskbar ser atualizado. Pedidos de permissão e perguntas múltiplas são respondidos no próprio T3, e threads de outras máquinas não aparecem.

## Licença

MIT

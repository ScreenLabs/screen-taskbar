# Screen Taskbar

Widgets dentro da própria taskbar do Windows 11, no espaço vazio à esquerda:

- chats do Orca: o que está esperando você aparece com nome; os outros viram contagem (amarelo esperando, azul rodando, verde terminou). Clicar traz o Orca pra frente; passar o mouse lista os chats;
- quantos jogadores estão online na Screen, com o ícone do servidor;
- uso de CPU e RAM.

Não ocupa espaço da tela, some quando um jogo está em tela cheia e liga junto com o Windows.

Dica: desligue o botão **Widgets** (clima) em Configurações › Personalização › Barra de tarefas para liberar o espaço da esquerda.

## Instalar

Rode `Screen Taskbar_<versão>_x64-setup.exe`. Na primeira execução ele se registra para iniciar com o Windows.

## Compilar

Precisa de Node 20+, Rust (toolchain `stable-msvc`) e Visual Studio Build Tools com C++.

```
npm install
npm run tauri dev
npm run tauri build
```

O instalador sai em `src-tauri/target/release/bundle/nsis/`.

Testes: `cargo test --manifest-path src-tauri/Cargo.toml` (os testes ao vivo de ping e Orca rodam com `-- --ignored`).

## Configuração

`%APPDATA%\screen-taskbar\config.toml`, criado na primeira execução:

```toml
screen_host = "redescreen.com"
screen_poll_secs = 30
orca_poll_secs = 3
system_poll_secs = 1
done_window_mins = 30
```

`orca_cli = "C:/caminho/orca.exe"` força o executável do Orca; sem ele, usa `ORCA_CLI_COMMAND` ou `orca` do PATH.

## Licença

MIT

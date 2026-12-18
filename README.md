# Screen Taskbar

Faixa fina que fica em cima da taskbar do Windows e mostra:

- os chats do Orca (rodando, esperando você, terminou);
- quantos jogadores estão online na Screen;
- uso de CPU e RAM.

## Como compilar

Precisa de Node 20+, Rust (toolchain `stable-msvc`) e Visual Studio Build Tools com C++.

```
npm install
npm run tauri dev
npm run tauri build
```

O instalador sai em `src-tauri/target/release/bundle/nsis/`.

## Configuração

`%APPDATA%\screen-taskbar\config.toml`, criado na primeira execução.

## Licença

MIT

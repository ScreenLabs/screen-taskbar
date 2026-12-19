# Taskbar

Widgets dentro da própria taskbar do Windows 11, no espaço vazio à esquerda:

- **chats do Orca e threads do T3 Code**: "1 esperando você · 7 rodando · 2 terminaram". Fica vermelho quando alguém espera há 10 minutos ou mais. Clicando abre um painel com cada chat (repo, há quanto tempo, última mensagem), e dá pra responder quem está te esperando ali mesmo. Clicar numa thread do T3 abre ela no app;
- **avisos na barra**: quando um chat fica te esperando, termina ou falha, o aviso aparece por uns segundos no lugar do contador dos chats (clicando abre o painel). Quando a live ou a gravação do OBS começa, o OBS pisca; quando sai atualização, o ↑ Atualizar pisca. Sem barra visível (jogo em tela cheia), vira aviso do Windows;
- **quantos jogadores estão online na Screen**, com o ícone do servidor;
- **CPU, RAM e GPU**. Clicando mostra os 5 programas que mais gastam;
- **rede**: velocidade de download e upload, só das placas de verdade (WSL, Hyper-V e VPN não entram);
- **música tocando** (Spotify, YouTube ou qualquer player que o Windows reconheça), com voltar, pausar e pular. Barrinhas dançam no ritmo do som. Clicando no título abre capa, tempo e volume;
- **microfone**: clique muta ou desmuta todos os mics do Windows (vermelho e riscado quando mutado);
- **OBS**, só quando ele está aberto: **● REC** e **LIVE** com o tempo. Clicando traz o OBS pra frente. Para ver REC e LIVE, ligue o servidor WebSocket no OBS (Ferramentas › Configurações do WebSocket); a senha é lida sozinha do OBS;
- **bandeja**: solte arquivos ou pastas em cima da barra pra guardar (só o atalho, o arquivo fica onde está). Clicando na caixinha abre a lista: arraste de lá pra qualquer lugar, dois cliques abre, o X tira;
- **Vibrance**: cor de tela por jogo (vibração digital, brilho, contraste e gama). Vem desligado. Clicando, ligue, adicione o jogo e ajuste; as cores só mudam com ele na tela e voltam ao que eram quando ele sai.

Aparece na taskbar de **todos os monitores**.

Botão direito na barra › **Configurações…** abre o painel com:

- cada item da barra ligado ou desligado, e a ordem deles (arraste pela alça);
- os pedacinhos de cada item: clique no item e escolha o que aparece (a palavra "online", o "CPU", só o número do "rodando", as setinhas da rede, o nome da música...);
- Orca e T3 Code separados;
- todos os monitores ou só o principal;
- barrinhas no ritmo da música;
- cor de destaque (Padrão, 8 prontas ou qualquer cor);
- idioma: Automático (segue o idioma de exibição do Windows), Português ou English;
- avisos de "precisa de você" e de "terminou", com ou sem som;
- iniciar com o Windows.

Não ocupa espaço da tela, some no monitor onde um jogo está em tela cheia e liga junto com o Windows.

Dica: desligue o botão **Widgets** (clima) em Configurações › Personalização › Barra de tarefas para liberar o espaço da esquerda.

## Instalar

Baixe o `Taskbar_<versão>_x64-setup.exe` da última versão em [Releases](https://github.com/ScreenLabs/taskbar/releases) e rode. O Windows pode avisar que o app não é reconhecido (ele não é assinado); clique em "Mais informações" › "Executar assim mesmo".

A partir da 0.3.1 ele procura versão nova ao ligar e a cada 30 minutos. Quando acha, aparece o botão **↑ Atualizar** na barra: clicou, ele instala e volta sozinho. Se ninguém clicar em 1 hora, atualiza sozinho (menos com jogo em tela cheia aberto). Em Configurações › Sistema tem o botão **Procurar atualização**. Quem tem a 0.1.0 precisa instalar uma vez na mão.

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
1. Escreva o que mudou numa seção `## <versão>` no topo do `CHANGELOG.md` (em português, do ponto de vista de quem usa). Ela vira a descrição do release; sem ela o release falha.
1. Crie e envie a tag: `git tag v0.2.1 && git push origin v0.2.1`.
1. O GitHub Actions compila, assina e publica o instalador e o `latest.json`, que é de onde os apps instalados puxam a atualização.

A assinatura usa a chave privada nos secrets `TAURI_SIGNING_PRIVATE_KEY` e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` do repositório. Só a chave pública fica no código. Sem a chave privada não dá pra publicar atualização, então guarde uma cópia dela em lugar seguro.

## Configuração

`%APPDATA%\taskbar\config.toml`, criado na primeira execução. O painel de Configurações grava tudo aqui na hora.

```toml
screen_host = "redescreen.com"
screen_poll_secs = 30
orca_poll_secs = 3
t3_poll_secs = 3
system_poll_secs = 1
done_window_mins = 30
notify_waiting = true
notify_done = true
notify_sound = false
autostart = true
monitors = "all"
accent = "padrao"
visualizer = true
language = "auto"
order = ["orca", "screen", "system", "gpu", "network", "media", "mic", "obs", "tray", "vibrance"]

[show]
orca = true
t3 = true
screen = true
system = true
gpu = true
network = true
media = true
mic = true
obs = true
tray = true
vibrance = true

[parts]
"screen.word" = false
"orca.working.word" = false

[chat_colors]
waiting = "padrao"
working = "azul"
done = "verde"
```

`monitors` aceita `"all"` ou `"primary"`. `accent` aceita `padrao` (o visual original), `azul`, `verde`, `roxo`, `rosa`, `laranja`, `vermelho`, `ciano`, `amarelo` ou uma cor `"#rrggbb"`. `language` aceita `"auto"` (o idioma de exibição do Windows: português se ele estiver em português, inglês nos outros casos), `"pt"` ou `"en"`. Em `order`, nomes desconhecidos são ignorados e os que faltam entram no fim.

`[chat_colors]` pinta cada contador dos chats com `padrao` (a cor de hoje: laranja no esperando, a cor da barra nos outros), um dos nomes de `accent` ou `"#rrggbb"`.

`[parts]` guarda só o que foi mudado em relação ao padrão. Peças: `orca.waiting`, `orca.working`, `orca.done` (e `.word` de cada uma, a palavra depois do número), `screen.icon`, `screen.word`, `cpu`, `cpu.word`, `cpu.icon`, `ram`, `ram.word`, `ram.icon`, `gpu.word`, `gpu.icon`, `net.arrows`, `net.down`, `net.up`, `net.unit`, `media.note`, `media.title`, `media.buttons`, `obs.label`, `obs.time`, `tray.count`. Os ícones de CPU, RAM e GPU começam desligados, o resto ligado. O antigo `compact = true` vira as peças equivalentes na primeira vez que o app abre.

`orca_cli = "C:/caminho/orca.exe"` força o executável do Orca; sem ele, usa `ORCA_CLI_COMMAND` ou `orca` do PATH.

O T3 Code é achado sozinho em `%USERPROFILE%\.t3` (ou em `T3CODE_HOME`). O app só lê o banco local do T3 e responde pelo comando `t3`. Esse banco é interno do T3: se uma atualização mudar o formato, as threads do T3 somem da barra até o Taskbar ser atualizado. Pedidos de permissão e perguntas múltiplas são respondidos no próprio T3, e threads de outras máquinas não aparecem.

## Vibrance

A vibração digital passa pelo driver da placa (NVIDIA ou AMD); em outras placas funcionam só brilho, contraste e gama. O Taskbar nunca abre, lê nem manda mensagem pro processo do jogo: ele só olha qual janela está na frente e muda a cor do monitor.

- Os jogos ficam em `%APPDATA%\taskbar\vibrance.json`. Na primeira vez, os perfis do app Vibrance (`%APPDATA%\Vibrance\config.ini`) são copiados pra lá.
- Com o app Vibrance aberto, o Taskbar não mexe nas cores.
- Se o Taskbar cair no meio de um jogo, as cores de antes voltam quando ele abrir de novo.
- **Compartilhar** copia um texto `vibrance:...`. Quem copiar esse texto e abrir o painel recebe o convite pra importar.
- Esconder o item da barra também para as cores.

## Licença

MIT

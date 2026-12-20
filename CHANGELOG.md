# Changelog

## 0.9.4

- Mexer nas cores do **Vibrance** não muda mais a cor do Windows. Com o jogo na tela, a cor muda nele na hora. Sem o jogo, o valor só fica salvo.

## 0.9.3

- A barra volta sozinha mesmo quando o programa que abriu o Taskbar fecha e leva ele junto.

## 0.9.2

- As Configurações, os Chats e os outros painéis **abrem na hora**. Antes cada clique montava a janela do zero e demorava.

## 0.9.1

- O Taskbar anota quando abre e quando fecha, até pelo Sair. Se a barra sumir de novo, dá pra saber o motivo.

## 0.9.0

- Novo item **Vibrance** na barra: cada jogo com a sua vibração de cor, brilho, contraste e gama. Entra quando o jogo está na tela, e as cores de antes voltam quando ele sai.
- O Vibrance vem **desligado**: clique no ícone, ligue e adicione o jogo. Quem já usa o app Vibrance recebe os jogos prontos, e os códigos de compartilhar funcionam nos dois.
- Com o app Vibrance aberto, o Taskbar não mexe nas cores. Pra usar por aqui, feche o app.
- O Taskbar não abre mais o processo de outros programas, jogos inclusive, pra mostrar CPU e RAM ou pra levar você até um chat ou o OBS.

## 0.8.2

- Dá pra mostrar a **RAM em porcentagem** (42%) em vez de GB: Configurações › CPU e RAM › RAM em porcentagem.

## 0.8.1

- Nas Configurações, embaixo dos pedacinhos aparece uma **prévia** de como o item fica na barra.
- Depois de clicar num pedacinho pelo teclado, o foco continua nele.
- Quem usava o modo compacto volta a ver o "terminaram" um pouco apagado, igual antes.
- Os ícones da CPU e da RAM não piscam mais quando o app abre, e não sobram dois separadores juntos quando um item some.

## 0.8.0

- Dá pra escolher **cada pedacinho** da barra. Em Configurações, clique num item e acenda ou apague o que quiser: tirar a palavra "online" e deixar só o número, deixar só o número do "rodando", esconder só a RAM, as setinhas da rede, o nome da música...
- Ligar e desligar um item agora fica em "Mostrar na barra", embaixo do item escolhido.
- Dá pra escolher a **cor** do "esperando você", do "rodando" e do "terminou": clique em Chats nas Configurações. O padrão continua igual.
- O modo compacto saiu. Quem usava continua com a barra igual.

## 0.7.3

- O app não deixa mais o PC pesado quando fica **horas aberto com música tocando**. Antes o uso de processador ia subindo com o tempo, no Taskbar, no Spotify e no Windows.

## 0.7.2

- Se a barra fechar sozinha por algum motivo, ela **reabre em poucos segundos**. Sair pelo menu continua fechando de vez.
- Quando isso acontece, o motivo fica guardado em `%APPDATA%\taskbar\crash.log`, pra gente achar e consertar a causa.

## 0.7.1

- A barra não some mais de vez quando o Windows esconde a barra de tarefas por um instante (jogo em tela cheia, por exemplo). Ela volta sozinha.

## 0.7.0

- Avisos de chat aparecem **na própria barra**, no lugar do contador, sem esconder nada. Quando a live ou a gravação começa, o OBS pisca. Ele agora é um dos últimos a sumir quando falta espaço.
- Nova **Bandeja**: solte arquivos na barra pra guardar e depois arraste pra qualquer lugar (Discord, pasta, navegador).
- Enquanto toca música, a notinha vira **barrinhas** que dançam no ritmo. Dá pra desligar em Configurações › Aparência.

## 0.6.0

- O Taskbar agora fala **português e inglês**. Em Configurações › **Idioma** dá pra escolher Automático, Português ou English, e a troca vale na hora, sem reiniciar.
- No **Automático**, que é o padrão, ele segue o idioma de exibição do Windows: português se o Windows estiver em português, inglês nos outros casos. Se o teu Windows está em inglês e você quer o app em português, é só escolher Português ali.

## 0.5.2

- As threads do T3 Code que rodam no WSL agora aparecem nos chats, junto com as do Windows. Dá pra abrir e responder por ali do mesmo jeito. A distro precisa ter `python3`.

## 0.5.1

- Dá pra deixar só o Orca ou só o T3 Code nos chats. Esconder os chats na barra e mostrar de novo mantém a tua escolha.
- O app pesa menos no PC: o microfone e o OBS são checados de um jeito mais econômico.

## 0.5.0

- O app agora se chama **Taskbar**. Ao atualizar, a instalação antiga "Screen Taskbar" é removida sozinha e as tuas configurações vêm junto.

## 0.4.2

- Arrastar as partes da barra nas **Configurações** ficou bem melhor: o card sai do lugar e segue o mouse, os outros abrem espaço deslizando e ele encaixa ao soltar.

## 0.4.1

- A cor **Padrão** (o visual de antes, com ícones brancos) voltou e é a primeira das cores. Arrastar as partes na mini barra das Configurações agora funciona.
- O **OBS** diz o que está errado: servidor WebSocket desligado, senha recusada ou OBS ainda abrindo. Clicar traz a janela principal do OBS mesmo se ele estiver na bandeja.
- O ícone do **microfone** não volta mais pro estado antigo logo depois do clique, e o balão do **↑ Atualizar** mostra até 5 novidades.

## 0.4.0

- **Microfone** na barra: clique muta ou desmuta todos os mics do Windows. Mutado fica vermelho e riscado.
- **OBS** na barra quando ele está aberto: mostra **● REC** e **LIVE** com o tempo, e o clique traz o OBS pra frente. Precisa do servidor WebSocket ligado no OBS.
- **Cor de destaque** em Configurações › Aparência (8 prontas ou qualquer cor), e passar o mouse no **↑ Atualizar** mostra o que mudou na versão nova.
- **Configurações** com visual novo: uma mini barra no topo pra ligar, desligar e arrastar cada parte, e o painel agora é grafite e segue a tua cor.

## 0.3.3

- O menu do botão direito abre inteiro acima da barra: o **Sair** não fica mais escondido, e o menu não some sozinho ao abrir.
- O painel de **Configurações** abre na hora, sem congelar a barra nem aparecer cortado.

## 0.3.2

- O volume do painel de música agora é o volume geral do Windows, o mesmo do ícone de som da barra de tarefas.

## 0.3.1

- Procura versão nova a cada 30 minutos. Quando acha, aparece o botão **↑ Atualizar** na barra; se ninguém clicar em 1 hora, atualiza sozinho (menos com jogo em tela cheia aberto).
- Botão **Procurar atualização** em Configurações › Sistema.

## 0.3.0

- A barra aparece na taskbar de todos os monitores.
- Painel de **Configurações** (botão direito › Configurações…): ligar e desligar cada parte, mudar a ordem arrastando, todos os monitores ou só o principal, modo compacto, avisos com ou sem som e iniciar com o Windows.
- Uso da **GPU** e velocidade da **rede** na barra.
- Threads do **T3 Code** junto com os chats do Orca, com aviso e resposta pelo painel (PR #1).

## 0.2.0

- Clicando no indicador do Orca abre um painel com cada chat, e dá pra responder quem está te esperando ali mesmo.
- Avisos do Windows quando um chat precisa de você ou termina.
- Clicando em CPU ou RAM mostra os 5 programas que mais gastam.
- Música tocando na barra, com capa, tempo, voltar, pausar, pular e volume.
- Botão direito liga e desliga cada parte.
- Atualização automática.

## 0.1.0

- Primeira versão: chats do Orca, jogadores online na Screen, CPU e RAM dentro da taskbar.

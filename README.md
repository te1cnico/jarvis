# Jarvis — assistente de voz offline em Rust, em português

Assistente de voz pessoal que roda **no seu próprio PC (Windows)**, sem API paga e sem enviar sua voz para a nuvem. Você fala, ele entende, abre e fecha programas e sites, controla o computador e, se quiser, conversa com uma IA que também roda localmente.

> Projeto pessoal em evolução. Funciona no dia a dia do autor, mas ainda tem arestas. Contribuições são bem-vindas (veja a seção [Preciso de ajuda](#preciso-de-ajuda)).

---

## Sumário

1. [O que ele faz](#o-que-ele-faz)
2. [Como funciona](#como-funciona)
3. [Como abrir o CMD (Prompt de Comando)](#como-abrir-o-cmd-prompt-de-comando)
4. [Requisitos](#requisitos)
5. [Instalação passo a passo](#instalação-passo-a-passo)
6. [Atualizações (aviso de versão nova)](#atualizações-aviso-de-versão-nova)
7. [Como usar](#como-usar)
8. [Lista de comandos de voz](#lista-de-comandos-de-voz)
9. [Configuração (`data/config.json`)](#configuração-dataconfigjson)
10. [IA local com Ollama](#ia-local-com-ollama)
11. [Pesquisa na internet (opcional)](#pesquisa-na-internet-opcional)
12. [Versão portátil (levar para outro PC)](#versão-portátil-levar-para-outro-pc)
13. [Iniciar com o Windows](#iniciar-com-o-windows)
14. [Segurança e privacidade](#segurança-e-privacidade)
15. [Solução de problemas](#solução-de-problemas)
16. [Estrutura do projeto](#estrutura-do-projeto)
17. [Desenvolvimento e testes](#desenvolvimento-e-testes)
18. [Preciso de ajuda](#preciso-de-ajuda)
19. [Antes de subir para o GitHub](#antes-de-subir-para-o-github)
20. [Licenças e créditos](#licenças-e-créditos)

---

## O que ele faz

- **Ouve** pelo microfone, em português, **offline** (Whisper).
- **Fala** de volta com voz neural (Piper), também offline.
- **Abre e fecha programas e sites** instalados no PC (inclui apps fixados no Menu Iniciar e da Microsoft Store).
- **Controla o computador**: volume, mídia, janelas, captura de tela, travar, suspender, pastas do sistema, digitar por voz, pesquisar no Google, teclas de atalho.
- **Diz a hora e a data por extenso** e te chama pelo nome.
- **Aprende**: guarda apelidos de programas ("stream" = Steam) e frases novas de comando.
- **Conversa com IA local** (Ollama) quando a frase não é um comando.
- **Consulta a Wikipédia** só quando você pede "na internet" / "online".
- Modo **sempre ouvindo** com palavra de ativação (padrão: "computador").
- **Portátil**: dá para copiar a pasta para outro PC.

## Como funciona

```
 microfone ──► detecção de fala ──► Whisper (whisper.cpp) ──► texto
                                                                │
        ┌───────────────────────────────────────────────────────┘
        ▼
  palavra de ativação ("computador, ...") ── só no modo sempre
        │
        ▼
  1. cumprimentos           (bom dia, boa tarde...)
  2. pesquisa online        (só se pedir "na internet"/"online")
  3. comandos de sistema    (lista fixa: volume, janelas, pastas...)
  4. fechar programa        (processos abertos, nunca os do sistema)
  5. abrir programa/site    (catálogo + busca aproximada)
  6. classificador de intenção (TF-IDF + regressão logística, só age se confiança > 80%)
  7. IA local (Ollama)      (conversa; a resposta só é FALADA)
        │
        ▼
  resposta falada (Piper) e ação executada
```

O "cérebro" de intenções usa `linfa` (regressão logística) treinado a partir de `data/comandos.json`. Você pode ensinar frases novas durante o uso.

## Como abrir o CMD (Prompt de Comando)

Em alguns passos você vai precisar digitar um comando. Isso é feito no **CMD**, uma janela preta onde se digitam ordens. É mais simples do que parece:

1. Aperte a tecla **Windows** do teclado (ou clique no botão Iniciar).
2. Digite **cmd** (sem aspas). Vai aparecer **Prompt de Comando**.
3. Clique nele (ou aperte **Enter**). Abre uma janela preta com um texto piscando: é ali que se digita.

Outro jeito: aperte **Windows + R**, digite `cmd` e aperte Enter.

Como usar:
- **Copie** a linha do comando aqui do README, **clique com o botão direito** dentro da janela preta (isso cola) e aperte **Enter**.
- Depois do Enter, **espere**. Alguns comandos demoram vários minutos e mostram barras de progresso. Só termina quando voltar a aparecer o texto com `>` e o cursor piscando. **Não feche a janela antes.**
- Se aparecer vermelho ou "não é reconhecido como um comando interno", o programa não está instalado ou foi instalado com a janela já aberta: **feche o CMD, abra outro** e tente de novo.
- Para ir até a pasta do Jarvis: `cd /d C:\jarvis\jarvis` e Enter.
- Para fechar: digite `exit` e Enter, ou clique no X.

> Dica: a janela preta não é perigosa. Ela só faz o que você digita. Copie apenas comandos que estejam escritos neste README.

## Requisitos

| Item | Detalhe |
|---|---|
| Sistema | Windows 10/11 (64 bits). A maior parte do código compila também em Linux, mas os comandos de sistema são para Windows |
| Rust | toolchain estável + "Build Tools" do Visual Studio (C++) |
| Microfone | qualquer um; de mesa/gooseneck funciona melhor que o do notebook |
| RAM | 8 GB mínimo; 16 GB recomendado se usar IA local |
| Espaço | ~1 GB (Whisper small + Piper); +2 a 5 GB por modelo de IA |
| Whisper | [whisper.cpp](https://github.com/ggml-org/whisper.cpp) (`whisper-cli.exe`) + modelo `ggml-small.bin` |
| Voz | [Piper](https://github.com/rhasspy/piper) + voz `pt_BR-faber-medium` |
| IA local (opcional) | [Ollama](https://ollama.com) + um modelo (ex.: `qwen2.5:3b`) |

> Os binários e modelos **não** estão neste repositório (são grandes e têm licenças próprias). Baixe-os conforme abaixo.

## Instalação passo a passo

Escolha **uma** das duas opções.

### Opção A: pacote pronto (recomendada, não precisa programar)

1. Abra a página de downloads: <https://github.com/te1cnico/jarvis/releases/latest>.
2. Em **Assets**, clique em **Jarvis-windows.zip** para baixar.
3. Clique com o botão direito no arquivo baixado, **Extrair tudo...**, e escolha uma pasta simples, como `C:\jarvis`. Vai ficar `C:\jarvis\Jarvis`.
4. Leia o arquivo **LEIA-ME-PRIMEIRO.txt** dentro da pasta.
5. **Antes de abrir o Jarvis**, se o seu antivírus reclamar, adicione a pasta do Jarvis às exceções do antivírus (só a pasta, nunca o disco inteiro).
6. Dê dois cliques em **Instalar-Whisper-e-Piper.bat**. Ele baixa sozinho o Whisper (reconhecimento de voz) e o Piper (a voz masculina), cerca de 600 MB. Precisa de internet, leva de 5 a 20 minutos e termina com "PRONTO!". Se der erro, siga o passo a passo manual de [Whisper](#whisper-reconhecimento-de-voz) e [Piper](#piper-voz) abaixo.
7. Dê dois cliques em `Jarvis-texto.bat` para testar sem voz, e depois em `Jarvis-sempre.bat` ou `Jarvis-voz.bat`.

> O Windows pode mostrar "O Windows protegeu o computador" (SmartScreen) por ser um programa novo e sem assinatura paga. O código-fonte está neste repositório. Se confiar, clique em **Mais informações** e depois em **Executar assim mesmo**. Se o antivírus bloquear, adicione só a pasta do Jarvis às exceções, nunca o disco inteiro.

### Opção B: compilar você mesmo (para quem programa)

#### 1. Instalar o Rust
1. Baixe o instalador em <https://rustup.rs> e rode.
2. Aceite as opções padrão (instala também os Build Tools do Visual Studio, se faltarem).
3. **Feche e abra o CMD de novo** (veja [Como abrir o CMD](#como-abrir-o-cmd-prompt-de-comando)). Teste digitando: `cargo --version` e Enter. Deve aparecer um número de versão.

#### 2. Baixar o projeto
Sem instalar nada: na página do projeto no GitHub, clique no botão verde **Code** e depois em **Download ZIP**. Extraia em `C:\jarvis\jarvis`.

Ou, se você tem o Git, no CMD:
```
git clone https://github.com/te1cnico/jarvis.git C:\jarvis\jarvis
cd /d C:\jarvis\jarvis
```

#### 3. Compilar
No CMD, dentro da pasta do projeto (`cd /d C:\jarvis\jarvis`):
```
cargo build --release
```
Demora vários minutos na primeira vez. Espere aparecer `Finished release`. Os programas ficam em `target\release\`: `ouvir.exe` (voz) e `jarvis.exe` (texto).

Depois siga os passos do Whisper e do Piper abaixo (a pasta é `C:\jarvis\jarvis\whisper` e `...\piper`).

### Whisper (reconhecimento de voz)

*(O pacote pronto já tem o `Instalar-Whisper-e-Piper.bat`, que faz os passos de Whisper e Piper sozinho. Use os passos abaixo se ele falhar ou se você compilou o projeto.)*

1. Em <https://github.com/ggml-org/whisper.cpp/releases> baixe o pacote **binário** para Windows x64 (`whisper-bin-x64.zip`). Não é o "Source code".
2. Extraia dentro da pasta `whisper\` do Jarvis (o programa `whisper-cli.exe` pode ficar em uma subpasta, ex.: `whisper\Release\`).
3. Coloque o modelo `ggml-small.bin` na mesma pasta `whisper\`. Os modelos estão em <https://huggingface.co/ggerganov/whisper.cpp>. Use o botão de **download** do arquivo (é grande, cerca de 470 MB).

### Piper (voz)
1. Baixe o Piper para Windows em <https://github.com/rhasspy/piper/releases> e extraia na pasta `piper\` do Jarvis. O caminho esperado é `piper\piper\piper.exe`.
2. Baixe a voz `pt_BR-faber-medium.onnx` **e** `pt_BR-faber-medium.onnx.json` (Hugging Face: `rhasspy/piper-voices`, pasta `pt/pt_BR/faber/medium`) e coloque na pasta `piper\`.

> Dica: no Hugging Face, use o botão de **download** do arquivo, não o "abrir" (que mostra o texto do JSON no navegador).

### Abrir a janela do Jarvis (a forma mais fácil)

Dê dois cliques em **`Jarvis-janela.bat`**. Abre uma janela com seis abas (PAINEL, REGISTRO, CONFIGURAR, INSTALAR, APOIAR e CONTATO):

| Aba | O que faz |
|---|---|
| **Painel** | Botão **Iniciar escuta** / **Parar escuta**, um resumo das últimas linhas do registro (clique nele para abrir o registro completo) e o cartão "Do criador". Mostra o que falta instalar |
| **Registro** | Tudo o que o Jarvis ouviu e fez, com botão **Limpar** |
| **Configurar** | Seu nome, palavra de ativação, voz, chave de busca, o **fundo da janela** e as opções, sem editar arquivo. Ao salvar, guarda uma cópia `config.json.bak` |
| **Instalar** | Mostra se Whisper e Piper estão instalados e tem o botão **Instalar agora** |
| **Apoiar** | QR Code do Pix e do PayPal, com botão para copiar a chave Pix |
| **Contato** | E-mail, site do criador, outros apps do criador, versão, aviso de versão nova e link para baixar |

O visual segue o do VideoDesk (azul-ciano sobre fundo escuro, painéis com cantos de mira) e traz, ao fundo, o **rosto animado** (`assets/rosto.gif`), que fica mais claro quando o Jarvis está ouvindo. Para desligar a animação: aba **CONFIGURAR**, desmarque "Animação do rosto" (ou `"janela_animacao": false` no `config.json`).

#### Trocar o fundo da janela
Em **CONFIGURAR**, na parte **Fundo da janela**, clique em **Escolher arquivo**, escolha um **GIF** (animado), **PNG** ou **JPG** de até 20 MB e clique em **Salvar**. Para voltar ao rosto que vem no Jarvis, clique em **Usar o padrão**.

Também funciona sem a janela: coloque um arquivo `fundo.gif` dentro da pasta `data`.

**Quer usar um vídeo MP4?** Ele precisa virar GIF antes. Com o [ffmpeg](https://ffmpeg.org) instalado, no CMD (veja [Como abrir o CMD](#como-abrir-o-cmd-prompt-de-comando)), na pasta do vídeo:
```
ffmpeg -i meu-video.mp4 -an -vf "fps=12,scale=480:-1" fundo.gif
```
Quanto menor o GIF, menos memória a janela usa (o rosto que vem no Jarvis tem só 170 KB). Prefira vídeos curtos com fundo escuro, que ficam bonitos atrás do texto.

#### Cartão "Do criador"
No canto do PAINEL aparece um cartãozinho que divulga os outros apps do criador (PowerOn Remote e VideoDesk), trocando sozinho a cada poucos segundos. Para fechar, clique no **x**. Para desligar de vez, desmarque "Mostrar a divulgação..." em CONFIGURAR (ou `"janela_anuncios": false` no `config.json`). Os botões só abrem os endereços dos apps no navegador.

A janela só liga e desliga o mesmo `ouvir.exe --sempre` dos arquivos `.bat`. Ao fechar a janela, a escuta para.

### Abrir o Jarvis pelos arquivos `.bat`
Dê dois cliques em um destes arquivos (não precisa de CMD):

| Arquivo | Para quê |
|---|---|
| `Jarvis-janela.bat` | A janela do Jarvis (recomendado) |
| `Jarvis-voz.bat` | Modo Enter: aperte Enter e fale |
| `Jarvis-sempre.bat` | Sempre ouvindo: diga "computador, ..." |
| `Jarvis-texto.bat` | Sem voz: você digita os comandos (ótimo para testar) |

Na primeira vez, o Jarvis cria sozinho os arquivos `data\comandos.json` e `data\sites.json` (a partir de `*.padrao.json`). Eles guardam o que você ensinar, e **as atualizações nunca os sobrescrevem**.

## Atualizações (aviso de versão nova)

**Como o aviso funciona:** ao abrir, o Jarvis pergunta ao GitHub qual é a última versão publicada. Se houver uma maior que a sua, ele mostra na tela, em destaque, e fala: *"há uma versão nova do Jarvis. O endereço para baixar está na tela."* Se estiver sem internet, ou se não houver nada novo, ele não diz nada.

**O que ele envia:** só um pedido de leitura ao GitHub (que enxerga seu endereço de IP, como em qualquer site). Nada do que você fala ou do seu PC é enviado. Ele **não baixa nem instala nada sozinho**: quem atualiza é você.

**Como atualizar (Opção A):**
1. Abra a página que apareceu na tela (ou <https://github.com/te1cnico/jarvis/releases/latest>) e baixe o novo **Jarvis-windows.zip**.
2. **Feche o Jarvis** (feche a janela preta). Se ele estiver travado, no CMD: `taskkill /F /IM ouvir.exe`.
3. Clique com o botão direito no zip, **Extrair tudo...**, escolha `C:\jarvis` (o mesmo lugar) e confirme **Substituir os arquivos**.
4. Abra o Jarvis de novo. Pronto.

Seus dados ficam intactos, porque o zip **não contém** `config.json`, `comandos.json`, `sites.json`, `apelidos.json`, `programas.json`, nem as pastas `whisper` e `piper`.

**Para quem compilou (Opção B):** baixe o ZIP novo do código (ou rode `git pull`) e rode de novo `cargo build --release`.

**Para desligar o aviso:** no `data/config.json`, `"verificar_atualizacao": false`.

## Como usar

- **Modo texto** (`Jarvis-texto.bat`): digite `abrir calculadora`, `volume 30`, `apps` (lista os programas), `sair`.
- **Modo Enter** (`Jarvis-voz.bat`): aperte Enter, fale, aguarde 2–4 s. Nesse modo ele pergunta no teclado quando está em dúvida e aprende apelidos.
- **Modo sempre ouvindo** (`Jarvis-sempre.bat`): fale a palavra de ativação e o comando na mesma frase: *"computador, abre o Word"*. Frases sem a palavra de ativação são ignoradas. Nesse modo ele **não pergunta nada**: se está em dúvida, não age.

Falar bem:
- Diga o verbo claramente: "**abrir** Word", "**fechar** Telegram".
- Diga o nome do programa como aparece em `apps`.
- Palavras curtas e isoladas são as que o Whisper mais erra.

## Lista de comandos de voz

(Em modo sempre ouvindo, comece com "computador,")

| Categoria | Exemplos |
|---|---|
| Cumprimento | "bom dia", "boa tarde", "boa noite" |
| Hora e data | "que horas são", "que dia é hoje", "que dia da semana é hoje" |
| Programas | "abrir Word", "abre o PowerPoint", "fechar Telegram", "abrir o YouTube" |
| Volume | "aumentar o volume", "abaixar o volume", "volume 50", "volume no máximo", "silenciar" |
| Mídia | "pausar", "dar play", "próxima música", "música anterior" |
| Energia | "bloquear o computador", "suspender o computador", "reiniciar o computador" (pede confirmação no teclado), "cancelar desligamento", "desligar o computador" (pede confirmação no teclado) |
| Janelas | "minimizar tudo", "abrir área de trabalho", "trocar de janela", "maximizar a janela", "minimizar a janela", "fechar a janela" |
| Tela | "tirar print da tela" |
| Sistema | "gerenciador de tarefas", "abrir configurações", "abrir o calendário" (painel do relógio) |
| Pastas | "abrir downloads", "abrir documentos", "abrir galeria", "abrir músicas", "abrir vídeos", "abrir a lixeira", "este computador" |
| Digitar | "digite olá, tudo bem" (digita onde o cursor estiver) |
| Pesquisar | "pesquisar receita de bolo", "pesquisar X no youtube" (abre no navegador) |
| Mouse | "clicar", "clique duplo", "clique direito", "mouse para cima/baixo/esquerda/direita" (80 px; diga "muito" para 400 px), "mouse no centro". Só frases exatas: "clica no botão apagar" **não** clica |
| Ditado | "iniciar ditado": tudo que você falar é digitado onde o cursor estiver, sem precisar da palavra de ativação, até dizer "parar ditado" (só no modo sempre ouvindo) |
| Teclas | "copiar", "colar", "desfazer", "salvar", "selecionar tudo", "aperte enter", "rolar para baixo/cima", "nova aba", "fechar aba", "atualizar página" |
| Internet | "quem foi Santos Dumont na internet", "pesquise na internet Pedro Álvares Cabral" |
| Conversa | qualquer outra frase com 3+ palavras (precisa do Ollama) |

Observações:
- **Não existe** comando de voz para esvaziar a lixeira nem para apagar arquivos (de propósito).
- Frases com **negação** ("não", "nunca", "nem", "jamais") **nunca executam**.
- Desligar e reiniciar exigem confirmação **pelo teclado**.

## Configuração (`data/config.json`)

Todos os campos são opcionais. Exemplo completo:

```json
{
  "nome": "Seu Nome",
  "tratamento": "",
  "ativacao": "computador",
  "ativacao_extra": ["comptador", "computadô", "computadora"],
  "falar": true,
  "voz": "piper",
  "personalidade": true,
  "conversa": true,
  "internet": true,
  "busca_chave": "",
  "verificar_atualizacao": true,
  "janela_animacao": true,
  "repositorio": "te1cnico/jarvis",
  "ia_modelo": "qwen2.5:3b",
  "ia_endereco": "http://127.0.0.1:11434"
}
```

| Campo | O que faz |
|---|---|
| `nome` | Como ele te chama (se `tratamento` estiver vazio) |
| `tratamento` | Outro jeito de te chamar ("senhor", "chefe", ou seu nome) |
| `ativacao` | Palavra de ativação do modo sempre ouvindo |
| `ativacao_extra` | Outras grafias que o Whisper pode escrever. Variações parecidas ("computer", "comptador") também são aceitas automaticamente |
| `falar` | `false` = só escreve, não fala |
| `voz` | `"piper"` (padrão), `"kokoro"` (experimental, sai com sotaque americano) ou `"sistema"` (voz do Windows) |
| `personalidade` | `true` = frases variadas ao estilo Jarvis; `false` = frases simples |
| `conversa` | `false` desliga a conversa com IA local |
| `internet` | `false` desliga a consulta à Wikipédia |
| `busca_chave` | Chave gratuita do Tavily para buscar na internet inteira (vazio = só Wikipédia) |
| `janela_fundo` | Caminho de um GIF/PNG/JPG para o fundo da janela (vazio: o rosto que vem no Jarvis) |
| `janela_anuncios` | `true`: mostra o cartão "Do criador" na janela |
| `janela_animacao` | `true`: mostra o rosto animado no fundo da janela do Jarvis |
| `verificar_atualizacao` | `true`: avisa quando há versão nova no GitHub (`false` desliga) |
| `repositorio` | Repositório do projeto no GitHub (`dono/nome`), usado só no aviso de versão |
| `ia_modelo` | Modelo do Ollama |
| `ia_endereco` | Só aceita `127.0.0.1` / `localhost` |

> **Cuidado com a vírgula:** no JSON, todas as linhas terminam com vírgula, **menos a última**. Um erro de vírgula faz o Jarvis ignorar o arquivo inteiro.

Outros arquivos em `data/`:

| Arquivo | Conteúdo |
|---|---|
| `comandos.json` | Frases de exemplo de cada intenção (o que o classificador aprende) |
| `sites.json` | Sites que ele abre por voz (só endereços http/https) |
| `apelidos.json` | Apelidos de programas que você ensinou |
| `programas.json` | Programas cadastrados à mão: `{"Nome": "C:\\caminho\\programa.exe"}` |
| `dica.txt` | Nomes difíceis para o Whisper acertar (um por linha) |
| `usados.txt` | Programas que você mais abre (gerado sozinho) |
| `nao_entendi.txt` | Frases que ele não entendeu (gerado sozinho) |

## IA local com Ollama

Funciona assim: o **Ollama** é um programa gratuito que roda modelos de IA no seu PC. Quando você fala algo que não é comando, o Jarvis manda o texto para o Ollama (no seu próprio PC), e a resposta é **apenas falada**: nunca é executada.

1. Instale o Ollama: <https://ollama.com/download/windows>.
2. Baixe um modelo. Precisa de internet só nesta etapa e leva uns minutos (cerca de 2 GB):
   1. Abra o CMD (veja [Como abrir o CMD](#como-abrir-o-cmd-prompt-de-comando)). Se instalou o Ollama agora, **abra o CMD depois** de instalar.
   2. Copie esta linha, clique com o botão direito na janela preta para colar e aperte **Enter**:
      ```
      ollama pull qwen2.5:3b
      ```
   3. Espere as barras de progresso chegarem a 100% e aparecer `success`. **Não feche a janela antes.**
   4. Se aparecer "ollama não é reconhecido", feche o CMD, abra outro e repita.
3. Teste no CMD: `ollama run qwen2.5:3b`, escreva uma pergunta e aperte Enter. Para sair, digite `/bye`.
4. Com o Ollama aberto, o Jarvis já conversa. Para outro modelo, ajuste `ia_modelo`.

Referência de velocidade (Ryzen 5 5600GT, 16 GB, sem placa de vídeo dedicada):

| Modelo | Tamanho | Tempo típico por resposta | Qualidade |
|---|---|---|---|
| `qwen2.5:3b` | ~2 GB | 4–5 s | boa para conversa, inventa detalhes |
| `qwen2.5:7b` | ~4,7 GB | 10–18 s | mais precisa, mais lenta |

**Importante:** modelos pequenos **inventam fatos**, principalmente nomes de pessoas. Para fatos, use a pesquisa na internet.

Para parar: clique com o botão direito no ícone do Ollama perto do relógio e escolha **Quit**, ou coloque `"conversa": false`.

## Pesquisa na internet (opcional)

Só acontece quando você **pede explicitamente** com "internet", "online" ou "Wikipédia":

> "computador, quem foi Santos Dumont na internet"

Há três níveis:

| Pedido | O que acontece |
|---|---|
| "pesquise X" | Abre o Google no navegador, com a busca |
| "pesquise X na internet" (sem chave) | Consulta a **Wikipédia** em português e fala um resumo |
| "pesquise X na internet" (com chave) | Busca na **internet inteira** pelo Tavily e fala um resumo; se falhar, usa a Wikipédia |

### Busca na internet inteira (Tavily, opcional)
1. Crie uma conta gratuita em <https://app.tavily.com>. O plano gratuito tem 1.000 buscas por mês e, segundo a documentação, não pede cartão de crédito.
2. Copie a chave (começa com `tvly-`).
3. Cole no `data/config.json`: `"busca_chave": "tvly-...."`.
4. Reabra o Jarvis.

Atenção: com a chave ligada, **o assunto da busca sai do seu PC** e vai para o Tavily (e só quando você pede "na internet"). Não coloque a chave em lugar público: `data/config.json` está no `.gitignore`.

Limites: a IA local resume o que a busca trouxe e pode errar. Números falados (CNPJ, telefone) o Whisper escreve mal, por isso não há consulta de CNPJ.

## Versão portátil (levar para outro PC)

### Criar o pacote
1. Compile (`cargo build --release`).
2. Rode `Criar-pacote-portatil.bat`. Ele monta a pasta `Jarvis-portatil` com os programas, `data`, `whisper` e `piper`.
3. Copie a pasta `Jarvis-portatil` para um pendrive.

No outro PC basta dar dois cliques em `Jarvis-voz.bat` ou `Jarvis-sempre.bat`. O Jarvis lê os programas instalados **daquele** PC.

> Se você já tem um pacote funcionando no outro PC e só quer atualizar o programa, copie apenas `ouvir.exe` e `jarvis.exe`: copiar a pasta `data` inteira sobrescreve o que o outro PC aprendeu.

### Levar a IA local junto

O Ollama **não** vai dentro da pasta do Jarvis: precisa estar instalado no outro PC. O que dá para levar sem internet são os **modelos**.

**No seu PC (uma vez):**
1. Rode `Criar-pacote-portatil.bat` (se ainda não criou o pacote).
2. Rode `Copiar-IA-local-para-pacote.bat`. Ele copia os modelos de `%USERPROFILE%\.ollama\models` para `Jarvis-portatil\modelos-ollama`.
3. Para levar só um modelo, apague os outros antes: `ollama rm qwen2.5:7b`.

**No outro PC:**
1. Instale o Ollama (<https://ollama.com/download/windows>).
2. Dê dois cliques em `Instalar-IA-local.bat` (dentro da pasta do Jarvis portátil). Ele copia os modelos para `%USERPROFILE%\.ollama\models`.
3. Abra o `Jarvis-sempre.bat`.

Se o outro PC tem internet, é mais simples instalar o Ollama e rodar `ollama pull qwen2.5:3b`.

## Iniciar com o Windows

Só depois de tudo funcionando bem.

**Ativar:** dê dois cliques em `Ativar-inicio-com-windows.bat`. Ele cria um atalho do `Jarvis-sempre.bat` (minimizado) na pasta de inicialização do Windows. Reinicie o PC para testar.

**Desativar:** dê dois cliques em `Desativar-inicio-com-windows.bat`. Ele apaga o atalho.

Outras formas de desativar:
- `Ctrl + Shift + Esc`, aba **Aplicativos de inicialização**, ache **Jarvis** e clique em **Desabilitar**.
- `Win + R`, digite `shell:startup` e apague o arquivo **Jarvis**.
- Se ele já estiver aberto, feche a janela dele (ou `taskkill /F /IM ouvir.exe`).

Funciona também na versão portátil: os dois arquivos vão junto no pacote.

## Segurança e privacidade

- **Offline por padrão:** reconhecimento de voz, fala e IA rodam no PC. A internet só é usada quando você pede ("na internet", "online") e, ao abrir, para **uma** leitura do número da última versão no GitHub (desligue com `"verificar_atualizacao": false`). Nada do que você fala vai junto.
- **Atualização nunca é automática:** o aviso só mostra o endereço da página de download. Quem baixa e instala é você.
- **Sem execução de texto livre:** o que você fala **nunca** vira comando de terminal. Cada ação vem de uma lista fixa no código (`src/sistema.rs`, `src/acoes.rs`).
- **Texto livre só em dois lugares, protegidos:** "digite ..." (vai por variável de ambiente e área de transferência) e "pesquisar ..." (URL com tudo codificado em `%XX`).
- **Sites:** só endereços `http(s)://` que você cadastrou em `sites.json`; o que você fala nunca vira endereço.
- **Fechar programas:** nunca fecha processos do sistema (explorer, svchost, cmd, powershell etc.); só fecha à força (`/F`) com confirmação no teclado; títulos de abas de navegador não contam como "programa aberto".
- **Frases negadas não executam.**
- **IA local:** só aceita endereço da própria máquina; a resposta é só falada.
- **Confiança mínima:** o classificador só age acima de 80%.
- **Busca aproximada:** nome apenas parecido pergunta antes de abrir (modo Enter) e não abre nada no modo sempre ouvindo.

Se o antivírus bloquear um executável, **confira o SHA256** com o do site oficial antes de liberar, e libere apenas a pasta do Jarvis, nunca o disco inteiro.

## Solução de problemas

| Sintoma | Causa e solução |
|---|---|
| `Acesso negado` ao compilar | O Jarvis ainda está aberto. Feche a janela e rode `taskkill /F /IM ouvir.exe` e `taskkill /F /IM jarvis.exe` |
| Compilou mas nada mudou | Confira se terminou com `Finished release`. Se deu `error`, o programa antigo continua valendo |
| "Não ouvi nada. Confira o microfone" | Fale mais perto; confira o microfone padrão do Windows |
| Ele ouve e ignora a frase | Falta a palavra de ativação; veja `[ouvi] ...` no console e acrescente a grafia em `ativacao_extra` |
| Ele escreve nomes errados | Coloque o nome certo em `data/dica.txt` |
| Programa não aparece | Digite `apps`. Se não estiver lá, cadastre em `data/programas.json` |
| "Aviso: config inválido" | Erro de vírgula/aspas no `config.json` |
| Voz robótica ou baixa | `voz` deve ser `"piper"`; confira se `piper\piper\piper.exe` e a voz `.onnx` existem |
| "não achei o whisper-cli.exe" | O Whisper não está instalado: rode `Instalar-Whisper-e-Piper.bat` |
| A voz é de mulher | Está usando a voz do Windows porque o Piper não está instalado. Rode `Instalar-Whisper-e-Piper.bat` (a voz do Piper, faber, é masculina) |
| `[IA local indisponível]` | Ollama fechado ou modelo não baixado: `ollama pull NOME` |
| Resposta da IA errada | Modelos pequenos inventam; use "na internet" ou um modelo maior |
| Antivírus quarantenou arquivo | Veja a seção de segurança |

## Estrutura do projeto

```
jarvis/
├─ Cargo.toml
├─ README.md
├─ Jarvis-voz.bat / Jarvis-sempre.bat / Jarvis-texto.bat
├─ Criar-pacote-portatil.bat
├─ Copiar-IA-local-para-pacote.bat
├─ Ativar-inicio-com-windows.bat / Desativar-inicio-com-windows.bat
├─ LICENSE / .gitignore / LEIA-ME-PRIMEIRO.txt
├─ .github/workflows/publicar-versao.yml   (robô que gera o .zip de cada versão)
├─ portatil/                 (atalhos .bat que vão no pacote)
│  └─ Instalar-IA-local.bat (+ cópias dos .bat de iniciar com o Windows)
├─ data/                     (comandos.padrao.json, sites.padrao.json, config.exemplo.json; o resto é seu e fica fora do GitHub)
├─ examples/avaliar.rs       (mede a precisão do classificador)
└─ src/
   ├─ lib.rs                 cérebro (TF-IDF + regressão logística), negação
   ├─ main.rs                modo texto
   ├─ bin/janela.rs          janela (egui): liga/desliga a escuta, configurações, instalação, apoio
   ├─ bin/ouvir.rs           modo voz (microfone, Whisper)
   ├─ atualizacao.rs         aviso de versão nova (só lê o número da última versão no GitHub)
   ├─ terminal.rs            fluxo principal: cada frase passa por aqui
   ├─ audio.rs               detecção de fala, reamostragem, palavra de ativação
   ├─ whisper.rs             chama o whisper-cli
   ├─ fala.rs                voz (Piper / Kokoro / Windows)
   ├─ apps.rs                catálogo de programas e sites, busca aproximada
   ├─ processos.rs           fechar programas com segurança
   ├─ sistema.rs             comandos de sistema (volume, janelas, pastas...)
   ├─ acoes.rs               ações simples (calculadora, hora, desligar)
   ├─ social.rs              cumprimentos, hora e data por extenso
   ├─ config.rs              config.json e frases com personalidade
   └─ ia.rs                  IA local (Ollama) e Wikipédia
```

## Desenvolvimento e testes

```
cargo test                      # testes automáticos
cargo clippy --all-targets      # avisos de qualidade
cargo fmt                       # formatação
cargo run --example avaliar     # precisão do classificador
```

### Como lançar uma versão nova (para o autor)
1. Edite `version` no `Cargo.toml` (ex.: `0.5.0` para `0.6.0`) e faça o commit no GitHub Desktop.
2. Aba **History**, clique com o botão direito no seu último commit, **Create Tag...**, escreva `v0.6.0` (o mesmo número, com `v` na frente) e confirme.
3. Clique em **Push origin** (o GitHub Desktop envia a tag junto).
4. Em <https://github.com/te1cnico/jarvis/actions> o GitHub compila e, em 5 a 15 minutos, publica o **Jarvis-windows.zip** em **Releases**. **Não crie a release manualmente**: o robô cria.
5. Quem abrir o Jarvis a partir daí recebe o aviso de versão nova.

Se o robô falhar com "a tag não bate com o Cargo.toml", o número da tag e o do `Cargo.toml` estão diferentes. Corrija, apague a tag e crie de novo.

Princípios do projeto:
- **Investigar a causa raiz** antes de corrigir; se um erro se repete, auditar o código inteiro.
- Toda ação nova entra em **lista fixa** e vem com teste.
- Nada executa texto falado.
- Entregar sempre arquivos completos, com passo a passo.

## Preciso de ajuda

Procuro pessoas que queiram **construir comigo aplicativos com QR Code do Pix** e também melhorar o Jarvis.

### Apps com QR Code do Pix

Ideias de escopo (ajuste ao que você realmente quer fazer):
- Gerar **Pix Copia e Cola e QR Code estático** (padrão BR Code, EMV®, com CRC16) a partir de chave, valor e descrição.
- Gerar cobranças **dinâmicas** integradas a um PSP/banco via API oficial.
- Leitor/validador de QR Code Pix.
- Pequeno app para comércio local (balcão, entregas, serviços) que gera o QR na tela e confere o pagamento.

O que eu procuro:
- Quem já trabalhou com a especificação do Pix do Banco Central e o formato BR Code.
- Ajuda com **segurança**: nunca guardar chaves de API, certificados ou dados de clientes no código.
- Ajuda com **interface** (desktop e celular) e publicação.
- Revisão de código e testes.

### Quer ajudar com uma contribuição em dinheiro?

(Também aparece na aba **Apoie** da janela do Jarvis.)

Se o projeto te ajudou e você quiser apoiar o desenvolvimento, é totalmente opcional:

- **Chave Pix (aleatória):** `daaa8782-8873-4947-8933-a44ccd2612cc`
- **QR Code (o valor você informa na hora de pagar):**

<img src="docs/pix-qrcode.jpg" alt="QR Code Pix para apoiar o projeto" width="260">

- **PayPal** (de qualquer país): <https://www.paypal.com/qrcodes/p2pqrc/PBJX3EJMY9RBL>

<img src="docs/paypal-qrcode.png" alt="QR Code PayPal para apoiar o projeto" width="260">

Confira o nome do recebedor (Ezequiel Schuster) no app do seu banco ou do PayPal antes de confirmar. O dinheiro não dá direito a suporte nem a funções específicas.

> **Aviso de segurança:** estes são os únicos dados de pagamento do repositório (uma chave Pix aleatória e um QR do PayPal), destinados a receber apoio. Nunca publique outras chaves, tokens, certificados nem dados de clientes. Use dados fictícios nos exemplos.

### Melhorias que eu gostaria de receber no Jarvis
- Palavra de ativação dedicada (wake word) mais leve que o Whisper contínuo.
- Versão para **ESP32-S3** (microfone I2S + alto-falante) como satélite de voz (veja `PLANO-ESP32-S3.md`).
- Controle de brilho do monitor (precisa de DDC/CI em monitores externos; o comando do Windows só vale para notebook).
- Mouse por voz mais completo (hoje só clique e mover em passos).
- Identificação do locutor.
- Voz feminina natural em português (a Kokoro atual sai com sotaque americano).
- Suporte a Linux e macOS nos comandos de sistema.
- Mais testes com áudio gravado real.

### Como contribuir
1. Abra uma **issue** descrevendo o que quer fazer.
2. Faça um fork, crie uma branch e rode `cargo fmt`, `cargo clippy --all-targets` e `cargo test` antes do pull request.
3. Todo comando novo precisa de teste e de entrada em lista fixa.

Contato: **te1cnico@gmail.com** (também na aba **CONTATO** da janela do Jarvis) ou abra um *Issue* na página do projeto. Site do criador: <https://informatica-ezequiel.web.app>.

## Antes de subir para o GitHub

**Não envie** estas coisas (o `.gitignore` do projeto já bloqueia todas):

| Não enviar | Motivo |
|---|---|
| `target/` | Arquivos compilados, enormes |
| `whisper/`, `piper/`, `kokoro/` | Binários e modelos grandes, com licenças próprias |
| `Jarvis-portatil/` | Cópia do projeto com tudo dentro |
| `data/config.json` | Seu nome, suas preferências e a chave de busca |
| `data/comandos.json`, `data/sites.json` | O que você ensinou (os `*.padrao.json` vão no lugar) |
| `data/apelidos.json`, `data/usados.txt`, `data/nao_entendi.txt` | Dados pessoais de uso |
| `data/programas.json` | Caminhos do seu PC |
| qualquer `.wav` ou áudio | Pode conter sua voz |

### Passo a passo com o GitHub Desktop (sem CMD)
1. Instale o **GitHub Desktop** (<https://desktop.github.com>) e entre na sua conta do GitHub.
2. **File**, **Add local repository...**, escolha `C:\jarvis\jarvis`. Se disser que não é um repositório, clique em **create a repository** e confirme (nome: `jarvis`).
3. Olhe a lista **Changes** à esquerda. **Confira** que não aparecem `target`, `whisper`, `piper`, `config.json`, `apelidos.json`, `programas.json` nem `.wav`. Se aparecer algum, **não continue** e me avise.
4. Embaixo à esquerda, em **Summary**, escreva `Primeira versão do Jarvis` e clique em **Commit to main**.
5. Clique em **Publish repository**. **Desmarque** "Keep this code private" se quiser que outras pessoas baixem. Confirme.
6. O endereço do projeto será `https://github.com/te1cnico/jarvis`. O nome do repositório tem de ser **jarvis**.
7. O projeto já aponta para `te1cnico/jarvis` (em `src/atualizacao.rs`, `data/config.exemplo.json` e neste README). Se você usar outro nome de repositório, troque nesses três lugares, senão o aviso de atualização não acha a página.
8. Lance a primeira versão (veja [Como lançar uma versão nova](#como-lançar-uma-versão-nova-para-o-autor)). Só depois dela existe o botão de download em **Releases**.
9. Em **Settings** do repositório, **General**, confira o nome e a descrição, e em **Issues** deixe ativado, para as pessoas poderem pedir ajuda.

Dica: depois de publicar, edite a descrição do repositório (engrenagem ao lado de "About") com algo como: *Assistente de voz offline em Rust, em português*.

### Licença
O código é MIT (arquivo `LICENSE`). Confira o nome do autor no arquivo.

## Licenças e créditos

- Código deste projeto: MIT (veja `LICENSE`).
- [whisper.cpp](https://github.com/ggml-org/whisper.cpp) e modelos Whisper (OpenAI), [Piper](https://github.com/rhasspy/piper) e vozes, [Ollama](https://ollama.com) e os modelos de IA: **cada um tem licença própria**. Leia as licenças antes de redistribuir qualquer binário ou modelo.
- Bibliotecas Rust: `linfa`, `ndarray`, `serde`, `chrono`, `cpal`, `ureq`, `unicode-normalization`.
- "Jarvis" é apenas o nome do projeto, em homenagem ao assistente da ficção. Este projeto não tem relação com nenhuma empresa ou obra.

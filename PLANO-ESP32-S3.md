# Plano: satélite de voz com ESP32-S3

Objetivo: falar com o Jarvis de outro cômodo. Um ESP32-S3 com microfone e alto-falante fica na parede; o **PC continua fazendo o trabalho pesado** (Whisper, comandos, IA, voz). O ESP32 só ouve, manda o áudio pela rede Wi-Fi e toca a resposta.

> Status: **é um plano, não está implementado nem testado.** Eu (o assistente que escreveu o Jarvis) não tenho a placa nem como rodar firmware aqui. Escrever o firmware às cegas, sem conferir o modelo exato da placa, daria código que não compila ou não funciona. A ideia é implementar quando a placa chegar e você disser o modelo.

## Como vai funcionar

```
 [ESP32-S3]                                   [PC com o Jarvis]
 microfone I2S ──► detecta "computador" ─┐
                   (no próprio chip)      │  Wi-Fi (rede de casa)
                                          ├──► recebe o áudio (16 kHz, mono)
                                          │    Whisper ► comando ► ação / IA
 alto-falante ◄── toca a resposta ◄───────┘◄── devolve a resposta falada (Piper, .wav)
```

Duas formas de ativar:
1. **Botão** (mais simples, funciona sempre): aperta e fala.
2. **Palavra de ativação no chip** (ESP-SR / WakeNet): fica ouvindo. A Espressif tem poucos modelos prontos, e **eu não confirmei** se existe um para "Jarvis" ou "computador" em português. Se não houver, dá para treinar um modelo próprio ou usar o botão.

## Peças

| Peça | Função | Observação |
|---|---|---|
| ESP32-S3 com **PSRAM** (ex.: N16R8) | Cérebro do satélite | Para reconhecimento de palavra de ativação no chip é preciso PSRAM. Confirme o modelo da sua placa |
| Microfone I2S **INMP441** (ou SPH0645) | Ouvir | Digital, bom para voz próxima |
| Amplificador I2S **MAX98357A** | Tocar o som | Liga direto no alto-falante |
| Alto-falante 4 a 8 Ω, 3 W | Falar | |
| Fonte USB 5 V | Energia | |
| Botão (opcional) | Apertar para falar | |

Ligações (pinos são **sugestão**, ajuste ao seu modelo de placa):
- INMP441: `VDD`→3V3, `GND`→GND, `SCK`→GPIO a escolher, `WS`→GPIO a escolher, `SD`→GPIO a escolher, `L/R`→GND.
- MAX98357A: `VIN`→5V, `GND`→GND, `BCLK`/`LRC`/`DIN`→3 GPIOs a escolher (um barramento I2S separado do microfone).

## Etapas

1. **Placa chegou:** testar piscar um LED e conectar no Wi-Fi.
2. **Microfone:** gravar 5 segundos em 16 kHz e enviar para o PC; ouvir o `.wav` para conferir a qualidade.
3. **Servidor no PC:** novo programa `satelite.exe` (Rust) que recebe o áudio, roda `Whisper` e o mesmo `tratar` do Jarvis, e devolve a resposta em `.wav` (Piper).
4. **Alto-falante:** tocar o `.wav` recebido.
5. **Palavra de ativação:** primeiro com botão; depois testar o WakeNet.
6. **Acabamento:** reconectar sozinho se cair o Wi-Fi, LED de estado (ouvindo, pensando, falando), caixa/suporte.

## Segurança (importante)

- Só na **rede local**: o servidor do PC não deve ser acessível pela internet.
- Um **token** (senha) no cabeçalho de cada envio, para ninguém na rede mandar comando ao seu PC.
- O satélite **não executa nada**: só manda áudio e toca som. Quem decide o que fazer é o Jarvis no PC, com as mesmas regras de segurança de sempre (lista fixa, confirmação no teclado para desligar).
- O microfone fica ouvindo: use a palavra de ativação no chip para **não enviar áudio contínuo** ao PC, e deixe um botão físico de mudo.

## Limites esperados

- Latência: Whisper no PC leva 2 a 4 s, mais o tempo de rede. Sensação parecida com a de agora.
- Um microfone I2S simples ouve bem a 1 a 2 metros, mas pior com TV ligada.
- Ainda não existe suporte a mais de um satélite ao mesmo tempo, nem identificação de quem falou.

## O que preciso de você para começar

- O **modelo exato** da placa ESP32-S3 (o nome impresso na placa ou no anúncio).
- Se já tem o microfone INMP441 e o amplificador MAX98357A.
- Se prefere começar com botão (recomendado) ou direto com palavra de ativação.

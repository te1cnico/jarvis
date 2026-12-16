//! Modo voz, 100% offline, com Whisper.
//!   ouvir            (aperte Enter e fale)
//!   ouvir --sempre   (diga "computador, ...")

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SizedSample};
use jarvis::audio::{depois_da_ativacao, para_mono_i16, Reamostrador, Segmentador, TAXA_VOZ};
use jarvis::terminal::{ler, Assistente};
use jarvis::whisper::Whisper;
use jarvis::Res;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

fn abrir_stream<T>(
    mic: &cpal::Device,
    config: &cpal::StreamConfig,
    envio: Sender<Vec<i16>>,
) -> Res<cpal::Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let canais = config.channels as usize;
    let stream = mic.build_input_stream(
        config,
        move |dados: &[T], _: &cpal::InputCallbackInfo| {
            let amostras = dados.iter().map(|&s| f32::from_sample(s));
            // Se o programa estiver fechando, não há quem receba: tudo bem.
            let _ = envio.send(para_mono_i16(amostras, canais));
        },
        |e| eprintln!("Erro no microfone: {e}"),
        None,
    )?;
    Ok(stream)
}

struct Microfone {
    _stream: cpal::Stream,
    audio: Receiver<Vec<i16>>,
    rs: Reamostrador,
    seg: Segmentador,
}

impl Microfone {
    fn ligar() -> Res<Self> {
        let mic = cpal::default_host()
            .default_input_device()
            .ok_or("nenhum microfone encontrado")?;
        let suportado = mic.default_input_config()?;
        let taxa = suportado.sample_rate().0 as f32;
        let formato = suportado.sample_format();
        let config: cpal::StreamConfig = suportado.into();
        let (envio, audio) = channel();
        let stream = match formato {
            cpal::SampleFormat::F32 => abrir_stream::<f32>(&mic, &config, envio)?,
            cpal::SampleFormat::I16 => abrir_stream::<i16>(&mic, &config, envio)?,
            cpal::SampleFormat::U16 => abrir_stream::<u16>(&mic, &config, envio)?,
            cpal::SampleFormat::I32 => abrir_stream::<i32>(&mic, &config, envio)?,
            outro => return Err(format!("formato de áudio não suportado: {outro}").into()),
        };
        stream.play()?;
        Ok(Microfone {
            _stream: stream,
            audio,
            rs: Reamostrador::new(taxa, TAXA_VOZ),
            seg: Segmentador::new(),
        })
    }

    /// Descarta o que foi captado enquanto a IA falava ou trabalhava.
    fn limpar(&mut self) {
        while self.audio.try_recv().is_ok() {}
        self.seg = Segmentador::new();
    }

    /// Espera uma frase completa. Com `limite`, desiste se ninguém começar a falar.
    fn esperar_frase(&mut self, limite: Option<Duration>) -> Res<Option<Vec<i16>>> {
        let inicio = Instant::now();
        loop {
            match self.audio.recv_timeout(Duration::from_millis(200)) {
                Ok(bloco) => {
                    let convertido = self.rs.processar(&bloco);
                    if let Some(frase) = self.seg.alimentar(&convertido) {
                        return Ok(Some(frase));
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err("microfone desconectado".into()),
            }
            if limite.is_some_and(|l| inicio.elapsed() >= l) && !self.seg.falando() {
                return Ok(None);
            }
        }
    }
}

fn entender(w: &Whisper, amostras: &[i16], dica: &str) -> Res<String> {
    let inicio = Instant::now();
    println!("Entendendo...");
    let texto = w.transcrever(amostras, dica)?;
    println!("(levou {:.1}s)", inicio.elapsed().as_secs_f32());
    Ok(texto)
}

fn main() -> Res<()> {
    let sempre = std::env::args().any(|a| a == "--sempre");
    let raiz = jarvis::raiz();
    let whisper = Whisper::localizar(&raiz)?;
    let mut ia = Assistente::iniciar()?;
    let dica = ia.dica_de_voz();
    println!("Reconhecimento de voz: Whisper ({})", whisper.descricao());
    ia.avisar_atualizacao();

    if sempre {
        let mut mic = Microfone::ligar()?;
        println!(
            "Sempre ouvindo. Diga \"{} ...\" (Ctrl+C para sair).",
            ia.config.ativacoes().join(" / ")
        );
        loop {
            let Some(frase) = mic.esperar_frase(None)? else {
                continue;
            };
            let texto = entender(&whisper, &frase, &dica)?;
            if texto.is_empty() {
                continue;
            }
            println!("[ouvi] {texto}");
            // modo ditado: não precisa da palavra de ativação
            if ia.ditar(&texto) {
                mic.limpar();
                continue;
            }
            let ativacoes = ia.config.ativacoes();
            if let Some(comando) = ativacoes.iter().find_map(|a| depois_da_ativacao(&texto, a)) {
                println!("Comando: {comando}");
                ia.tratar(&comando, false)?;
            }
            mic.limpar();
        }
    }

    println!("Aperte Enter e fale. Digite 'apps' para listar ou 'sair' para encerrar.");
    while let Some(entrada) = ler("\n[Enter para falar] ") {
        if entrada.eq_ignore_ascii_case("sair") {
            break;
        }
        if entrada.eq_ignore_ascii_case("apps") {
            ia.listar();
            continue;
        }
        let frase = {
            // O microfone só fica ligado dentro deste bloco.
            let mut mic = Microfone::ligar()?;
            println!("Ouvindo... fale agora.");
            mic.esperar_frase(Some(Duration::from_secs(7)))?
        };
        let Some(frase) = frase else {
            println!("Não ouvi nada. Confira o microfone.");
            continue;
        };
        let texto = entender(&whisper, &frase, &dica)?;
        if texto.is_empty() {
            println!("Não consegui entender o áudio.");
            continue;
        }
        println!("Ouvi: {texto}");
        ia.tratar(&texto, true)?;
    }
    Ok(())
}

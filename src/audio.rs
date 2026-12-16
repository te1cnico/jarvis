//! Funções simples de áudio e de palavra de ativação.

use crate::normalizar;
use std::collections::VecDeque;
use std::path::Path;

/// Junta os canais em um só e converte de -1.0..1.0 para i16.
pub fn para_mono_i16(amostras: impl Iterator<Item = f32>, canais: usize) -> Vec<i16> {
    let todas: Vec<f32> = amostras.collect();
    todas
        .chunks(canais.max(1))
        .map(|c| {
            let media = c.iter().sum::<f32>() / c.len() as f32;
            (media.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
        })
        .collect()
}

/// O modelo de voz trabalha em 16 kHz; microfones costumam usar 44,1 ou 48 kHz.
pub const TAXA_VOZ: f32 = 16_000.0;

/// Converte a taxa de amostragem (média de pequenos grupos de amostras),
/// guardando o que sobrou entre um bloco e outro.
pub struct Reamostrador {
    passo: f64,
    janela: usize,
    pos: f64,
    resto: Vec<i16>,
}

impl Reamostrador {
    pub fn new(de: f32, para: f32) -> Self {
        let passo = (de / para) as f64;
        Reamostrador {
            passo,
            janela: (passo.round() as usize).max(1),
            pos: 0.0,
            resto: Vec::new(),
        }
    }

    pub fn processar(&mut self, entrada: &[i16]) -> Vec<i16> {
        if (self.passo - 1.0).abs() < 1e-6 {
            return entrada.to_vec();
        }
        let mut buf = std::mem::take(&mut self.resto);
        buf.extend_from_slice(entrada);
        let mut saida = Vec::with_capacity(entrada.len() / self.passo as usize + 1);
        while (self.pos as usize) + self.janela <= buf.len() {
            let i = self.pos as usize;
            let soma: i64 = buf[i..i + self.janela].iter().map(|&x| x as i64).sum();
            saida.push((soma / self.janela as i64) as i16);
            self.pos += self.passo;
        }
        let usados = (self.pos as usize).min(buf.len());
        self.resto = buf[usados..].to_vec();
        self.pos -= usados as f64;
        saida
    }
}

/// Grava um WAV de 16 bits, mono (formato que o Whisper lê).
pub fn escrever_wav(caminho: &Path, amostras: &[i16], taxa: u32) -> std::io::Result<()> {
    let dados = (amostras.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + amostras.len() * 2);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + dados).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&taxa.to_le_bytes());
    b.extend_from_slice(&(taxa * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&dados.to_le_bytes());
    for a in amostras {
        b.extend_from_slice(&a.to_le_bytes());
    }
    std::fs::write(caminho, b)
}

const FRAME: usize = 320; // 20 ms a 16 kHz
const PRE_ROLL: usize = 15; // 0,3 s antes da fala
const FIM_SILENCIO: u32 = 40; // 0,8 s de silêncio encerra a frase
const MIN_FALA: u32 = 8; // menos de 0,16 s de som alto é estalo, não fala
const MAX_FRASE: usize = 16_000 * 12;

/// Separa frases no áudio contínuo: começa quando o volume sobe acima do
/// ruído de fundo e termina depois de uma pausa.
pub struct Segmentador {
    pendente: Vec<i16>,
    pre: VecDeque<Vec<i16>>,
    fala: Vec<i16>,
    falando: bool,
    ruido: f64,
    acima: u32,
    silencio: u32,
    altos: u32,
}

impl Default for Segmentador {
    fn default() -> Self {
        Self::new()
    }
}

impl Segmentador {
    pub fn new() -> Self {
        Segmentador {
            pendente: Vec::new(),
            pre: VecDeque::new(),
            fala: Vec::new(),
            falando: false,
            ruido: 100.0,
            acima: 0,
            silencio: 0,
            altos: 0,
        }
    }

    pub fn falando(&self) -> bool {
        self.falando
    }

    /// Recebe áudio de 16 kHz. Devolve uma frase quando ela termina.
    pub fn alimentar(&mut self, amostras: &[i16]) -> Option<Vec<i16>> {
        self.pendente.extend_from_slice(amostras);
        let mut pronta = None;
        while self.pendente.len() >= FRAME {
            let frame: Vec<i16> = self.pendente.drain(..FRAME).collect();
            if pronta.is_none() {
                pronta = self.processar(frame);
            }
        }
        pronta
    }

    fn processar(&mut self, frame: Vec<i16>) -> Option<Vec<i16>> {
        let soma: f64 = frame.iter().map(|&x| (x as f64) * (x as f64)).sum();
        let rms = (soma / frame.len() as f64).sqrt();
        let limiar = (self.ruido * 3.0).max(400.0);

        if !self.falando {
            if rms <= limiar {
                self.ruido = 0.95 * self.ruido + 0.05 * rms;
                self.acima = 0;
            } else {
                self.acima += 1;
            }
            self.pre.push_back(frame);
            if self.pre.len() > PRE_ROLL {
                self.pre.pop_front();
            }
            if self.acima >= 3 {
                self.falando = true;
                self.silencio = 0;
                self.altos = self.acima;
                self.fala = self.pre.drain(..).flatten().collect();
            }
            return None;
        }

        if rms > limiar {
            self.silencio = 0;
            self.altos += 1;
        } else {
            self.silencio += 1;
        }
        self.fala.extend_from_slice(&frame);

        if self.silencio >= FIM_SILENCIO || self.fala.len() >= MAX_FRASE {
            let mut fala = std::mem::take(&mut self.fala);
            self.falando = false;
            self.acima = 0;
            if self.altos < MIN_FALA {
                return None;
            }
            let sobra = self.silencio.saturating_sub(10) as usize * FRAME;
            fala.truncate(fala.len().saturating_sub(sobra));
            return Some(fala);
        }
        None
    }
}

/// O Whisper erra a palavra de ativação ("computer", "comptador", "jares").
/// Aceita a palavra certa ou uma bem parecida: mesmas 3 primeiras letras e poucas
/// letras diferentes: palavras longas (8+ letras, como "computador") aceitam até um
/// terço de letras trocadas; as médias ("jarvis") só 1, porque "jardim" não é "jarvis"
/// (grafias como "jares" ficam em "ativacao_extra"). Menos de 5 letras: idêntica.
fn parece_ativacao(ouvida: &str, ativacao: &str) -> bool {
    if ouvida == ativacao {
        return true;
    }
    let n = ativacao.chars().count();
    n >= 5
        && ouvida.chars().take(3).eq(ativacao.chars().take(3))
        && crate::apps::levenshtein(ouvida, ativacao) <= if n >= 8 { n / 3 } else { 1 }
}

/// "computador abre a calculadora" -> Some("abre a calculadora")
pub fn depois_da_ativacao(frase: &str, ativacao: &str) -> Option<String> {
    let texto = normalizar(frase);
    let mut palavras = texto.split_whitespace().peekable();
    palavras.next_if(|p| ["ei", "oi", "ok"].contains(p));
    if !parece_ativacao(palavras.next()?, &normalizar(ativacao)) {
        return None;
    }
    let resto = palavras.collect::<Vec<_>>().join(" ");
    (!resto.is_empty()).then_some(resto)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn estereo_vira_mono() {
        let v = para_mono_i16([1.0, 1.0, -1.0, -1.0, 0.5, -0.5].into_iter(), 2);
        assert_eq!(v, vec![i16::MAX, -i16::MAX, 0]);
    }

    #[test]
    fn reamostra_48k_para_16k() {
        let mut r = Reamostrador::new(48_000.0, TAXA_VOZ);
        let mut total = 0;
        for _ in 0..100 {
            let saida = r.processar(&[1000i16; 480]);
            assert!(saida.iter().all(|&x| x == 1000));
            total += saida.len();
        }
        assert!((total as i64 - 16_000).abs() <= 3, "{total}");
    }

    #[test]
    fn reamostra_44k_e_16k_sem_mudar() {
        let mut r = Reamostrador::new(44_100.0, TAXA_VOZ);
        let n: usize = (0..50).map(|_| r.processar(&[500i16; 441]).len()).sum();
        assert!((n as i64 - 8_000).abs() <= 3, "{n}");
        let mut igual = Reamostrador::new(16_000.0, TAXA_VOZ);
        assert_eq!(igual.processar(&[1, 2, 3]), vec![1, 2, 3]);
    }

    fn tom(segundos: f64, amplitude: f64) -> Vec<i16> {
        (0..(16_000.0 * segundos) as usize)
            .map(|i| (amplitude * (i as f64 * 0.1).sin()) as i16)
            .collect()
    }

    fn rodar(audio: &[i16]) -> Vec<Vec<i16>> {
        let mut seg = Segmentador::new();
        audio.chunks(480).filter_map(|c| seg.alimentar(c)).collect()
    }

    #[test]
    fn separa_uma_frase_no_meio_do_silencio() {
        let mut audio = vec![0i16; 16_000];
        audio.extend(tom(1.0, 8000.0));
        audio.extend(vec![0i16; 24_000]);
        let frases = rodar(&audio);
        assert_eq!(frases.len(), 1);
        let s = frases[0].len() as f64 / 16_000.0;
        assert!((1.0..1.7).contains(&s), "{s}");
    }

    #[test]
    fn silencio_e_estalo_nao_viram_frase() {
        assert!(rodar(&vec![0i16; 48_000]).is_empty());
        let mut audio = vec![0i16; 8_000];
        audio.extend(tom(0.1, 9000.0));
        audio.extend(vec![0i16; 24_000]);
        assert!(rodar(&audio).is_empty());
    }

    #[test]
    fn duas_frases_separadas() {
        let mut audio = vec![0i16; 8_000];
        for _ in 0..2 {
            audio.extend(tom(0.8, 7000.0));
            audio.extend(vec![0i16; 24_000]);
        }
        assert_eq!(rodar(&audio).len(), 2);
    }

    #[test]
    fn wav_tem_cabecalho_correto() {
        let f = std::env::temp_dir().join(format!("jarvis_wav_{}.wav", std::process::id()));
        escrever_wav(&f, &[1, -2, 3], 16_000).unwrap();
        let b = std::fs::read(&f).unwrap();
        assert_eq!(b.len(), 44 + 6);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(&b[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes(b[24..28].try_into().unwrap()), 16_000);
        assert_eq!(i16::from_le_bytes(b[46..48].try_into().unwrap()), -2);
        std::fs::remove_file(f).unwrap();
    }

    #[test]
    fn volume_estourado_e_limitado() {
        assert_eq!(para_mono_i16([3.0].into_iter(), 1), vec![i16::MAX]);
    }

    #[test]
    fn exige_a_palavra_de_ativacao() {
        let r = depois_da_ativacao("computador abre a calculadora", "computador");
        assert_eq!(r.as_deref(), Some("abre a calculadora"));
        let r = depois_da_ativacao("ei computador desligar o computador", "computador");
        assert_eq!(r.as_deref(), Some("desligar o computador"));
        assert_eq!(depois_da_ativacao("abre a calculadora", "computador"), None);
        assert_eq!(
            depois_da_ativacao("desligar o computador", "computador"),
            None
        );
        assert_eq!(depois_da_ativacao("computador", "computador"), None);
        // grafias que o Whisper realmente escreveu
        for ouvido in [
            "Computer, Abre o calendário",
            "Comptador, abre o calendário",
        ] {
            assert_eq!(
                depois_da_ativacao(ouvido, "computador").as_deref(),
                Some("abre o calendario"),
                "{ouvido}"
            );
        }
        assert_eq!(
            depois_da_ativacao("Jarvi, que horas são?", "jarvis").as_deref(),
            Some("que horas sao")
        );
        // palavras comuns, sem parentesco com a palavra de ativação, não ativam
        for tolo in ["jardim abre o word", "pessoal abre o word", "abre o word"] {
            assert!(depois_da_ativacao(tolo, "computador").is_none(), "{tolo}");
            assert!(depois_da_ativacao(tolo, "jarvis").is_none(), "{tolo}");
        }
        assert_eq!(depois_da_ativacao("", "computador"), None);
    }
}

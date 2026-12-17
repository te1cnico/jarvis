//! Voz de resposta, offline.
//! 0) Se houver a pasta `kokoro` (programa sherpa-onnx + modelo), usa a voz feminina neural.
//! 1) Se houver a pasta `piper` (programa + voz .onnx), usa a voz neural do Piper.
//! 2) Senão, usa a voz do próprio sistema (mais robótica).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

#[cfg(windows)]
const SCRIPT: &str = "Add-Type -AssemblyName System.Speech; \
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
$v = $s.GetInstalledVoices() | Where-Object { $_.VoiceInfo.Culture.Name -eq 'pt-BR' } | Sort-Object { $_.VoiceInfo.Gender -ne 'Male' } | Select-Object -First 1; \
if ($v) { $s.SelectVoice($v.VoiceInfo.Name) }; \
$s.Speak($env:JARVIS_FALA)";

pub struct Piper {
    exe: PathBuf,
    modelo: PathBuf,
}

/// Últimas linhas que o programa escreveu ao falhar.
fn fim_do_erro(quem: &str, stderr: &[u8]) -> String {
    let texto = String::from_utf8_lossy(stderr);
    let linhas: Vec<&str> = texto.lines().filter(|l| !l.trim().is_empty()).collect();
    let fim = linhas[linhas.len().saturating_sub(3)..].join(" | ");
    if fim.is_empty() {
        format!("{quem} não gerou o áudio")
    } else {
        format!("{quem} falhou: {fim}")
    }
}

fn achar(pasta: &Path, prof: u32, serve: &dyn Fn(&str) -> bool) -> Option<PathBuf> {
    if prof == 0 {
        return None;
    }
    let lista = fs::read_dir(pasta).ok()?;
    let mut subpastas = Vec::new();
    for item in lista.flatten() {
        let p = item.path();
        if p.is_dir() {
            subpastas.push(p);
            continue;
        }
        let nome = p.file_name()?.to_string_lossy().to_lowercase();
        if serve(&nome) {
            return Some(p);
        }
    }
    subpastas.iter().find_map(|s| achar(s, prof - 1, serve))
}

impl Piper {
    pub fn localizar(pasta: &Path) -> Option<Piper> {
        let exe = achar(pasta, 3, &|n| n == "piper.exe" || n == "piper")?;
        let modelo = achar(pasta, 3, &|n| n.ends_with(".onnx"))?;
        Some(Piper { exe, modelo })
    }

    /// Gera o áudio (WAV) da frase.
    pub fn sintetizar(&self, texto: &str, wav: &Path) -> std::io::Result<()> {
        let mut cmd = Command::new(&self.exe);
        if let Some(pasta) = self.exe.parent() {
            cmd.current_dir(pasta); // as DLLs e o espeak-ng-data ficam ao lado
        }
        let mut filho = cmd
            .arg("--model")
            .arg(&self.modelo)
            .arg("--output_file")
            .arg(wav)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        if let Some(mut entrada) = filho.stdin.take() {
            let uma_linha = texto.replace(['\n', '\r'], " ");
            entrada.write_all(uma_linha.as_bytes())?;
            entrada.write_all(b"\n")?;
        } // a entrada fecha aqui
        let saida = filho.wait_with_output()?;
        if saida.status.success() && wav.exists() {
            Ok(())
        } else {
            Err(std::io::Error::other(fim_do_erro("o piper", &saida.stderr)))
        }
    }
}

/// Voz feminina em português (Kokoro, via sherpa-onnx). Número da voz: 42 = pf_dora.
pub struct Kokoro {
    exe: PathBuf,
    pasta_modelo: PathBuf,
    voz: u32,
}

impl Kokoro {
    pub fn localizar(pasta: &Path) -> Option<Kokoro> {
        let exe = achar(pasta, 4, &|n| {
            n == "sherpa-onnx-offline-tts.exe" || n == "sherpa-onnx-offline-tts"
        })?;
        let modelo = achar(pasta, 4, &|n| n == "model.onnx")?;
        let pasta_modelo = modelo.parent()?.to_path_buf();
        if !pasta_modelo.join("voices.bin").exists() || !pasta_modelo.join("tokens.txt").exists() {
            return None;
        }
        // para trocar de voz, escreva o número em kokoro/voz.txt (43 = pm_alex, 44 = pm_santa)
        let voz = fs::read_to_string(pasta.join("voz.txt"))
            .ok()
            .and_then(|t| t.trim().parse().ok())
            .unwrap_or(42);
        Some(Kokoro {
            exe,
            pasta_modelo,
            voz,
        })
    }

    pub fn sintetizar(&self, texto: &str, wav: &Path) -> std::io::Result<()> {
        let m = &self.pasta_modelo;
        let mut cmd = Command::new(&self.exe);
        if let Some(pasta) = self.exe.parent() {
            cmd.current_dir(pasta); // as DLLs ficam ao lado do programa
        }
        cmd.arg(format!("--kokoro-model={}", m.join("model.onnx").display()))
            .arg(format!(
                "--kokoro-voices={}",
                m.join("voices.bin").display()
            ))
            .arg(format!(
                "--kokoro-tokens={}",
                m.join("tokens.txt").display()
            ));
        if m.join("espeak-ng-data").is_dir() {
            cmd.arg(format!(
                "--kokoro-data-dir={}",
                m.join("espeak-ng-data").display()
            ));
        }
        let lexicos: Vec<String> = ["lexicon-us-en.txt", "lexicon-zh.txt"]
            .iter()
            .map(|l| m.join(l))
            .filter(|p| p.exists())
            .map(|p| p.display().to_string())
            .collect();
        if !lexicos.is_empty() {
            cmd.arg(format!("--kokoro-lexicon={}", lexicos.join(",")));
        }
        if m.join("dict").is_dir() {
            cmd.arg(format!("--kokoro-dict-dir={}", m.join("dict").display()));
        }
        let uma_linha = texto.replace(['\n', '\r'], " ");
        let saida = cmd
            .arg("--num-threads=4")
            .arg("--debug=0")
            .arg(format!("--sid={}", self.voz))
            .arg(format!("--output-filename={}", wav.display()))
            .arg(uma_linha) // o texto vai como argumento, nunca por um shell
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()?;
        if saida.status.success() && wav.exists() {
            Ok(())
        } else {
            Err(std::io::Error::other(fim_do_erro(
                "o kokoro",
                &saida.stderr,
            )))
        }
    }
}

fn kokoro() -> Option<&'static Kokoro> {
    static KOKORO: OnceLock<Option<Kokoro>> = OnceLock::new();
    KOKORO
        .get_or_init(|| Kokoro::localizar(&crate::raiz().join("kokoro")))
        .as_ref()
}

static MOTOR: OnceLock<String> = OnceLock::new();

/// "piper" (padrão): só a voz do Piper. "kokoro": Kokoro e, se falhar, Piper.
/// "sistema": só a voz do Windows.
pub fn definir_motor(nome: &str) {
    let _ = MOTOR.set(nome.trim().to_lowercase());
}

fn motor() -> &'static str {
    MOTOR.get().map(String::as_str).unwrap_or("piper")
}

fn piper() -> Option<&'static Piper> {
    static PIPER: OnceLock<Option<Piper>> = OnceLock::new();
    PIPER
        .get_or_init(|| Piper::localizar(&crate::raiz().join("piper")))
        .as_ref()
}

/// Toca um WAV e só volta quando termina.
fn tocar(wav: &Path) -> bool {
    #[cfg(windows)]
    let r = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "(New-Object System.Media.SoundPlayer $env:JARVIS_WAV).PlaySync()",
        ])
        .env("JARVIS_WAV", wav)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    #[cfg(target_os = "macos")]
    let r = Command::new("afplay").arg(wav).status();
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let r = Command::new("aplay").arg("-q").arg(wav).status();
    r.map(|s| s.success()).unwrap_or(false)
}

/// Tenta as vozes neurais, da preferida para a reserva.
/// Devolve o nome da que falou e, para cada uma que falhou, o motivo.
fn voz_neural(texto: &str) -> (Option<&'static str>, Vec<String>) {
    let wav = std::env::temp_dir().join(format!("jarvis_fala_{}.wav", std::process::id()));
    let mut motivos = Vec::new();
    let mut falou = None;
    let escolha = motor();
    if escolha == "sistema" {
        return (None, motivos);
    }

    if escolha == "kokoro" {
        if let Some(k) = kokoro() {
            let _ = fs::remove_file(&wav);
            match k.sintetizar(texto, &wav) {
                Ok(()) => {
                    aumentar_volume(&wav);
                    if tocar(&wav) {
                        falou = Some("kokoro");
                    } else {
                        motivos.push("kokoro: não consegui tocar o áudio".to_string());
                    }
                }
                Err(e) => motivos.push(format!("kokoro: {e}")),
            }
        } else {
            motivos.push("kokoro: pasta ou programa não encontrado".to_string());
        }
    }
    if falou.is_none() {
        if let Some(p) = piper() {
            let _ = fs::remove_file(&wav);
            match p.sintetizar(texto, &wav) {
                Ok(()) => {
                    aumentar_volume(&wav);
                    if tocar(&wav) {
                        falou = Some("piper");
                    } else {
                        motivos.push("piper: não consegui tocar o áudio".to_string());
                    }
                }
                Err(e) => motivos.push(format!("piper: {e}")),
            }
        } else {
            motivos.push("piper: pasta, programa ou voz (.onnx) não encontrados".to_string());
        }
    }
    let _ = fs::remove_file(&wav);
    (falou, motivos)
}

/// Deixa o volume do arquivo mais alto (até 90% do máximo), sem distorcer.
fn aumentar_volume(wav: &Path) {
    if let Ok(bytes) = fs::read(wav) {
        if let Some(novo) = normalizar_wav(&bytes) {
            let _ = fs::write(wav, novo);
        }
    }
}

/// Lê um WAV mono (16 bits ou decimal de 32 bits) e devolve outro de 16 bits
/// com o volume ajustado. `None` se não for um formato conhecido ou já estiver alto.
pub fn normalizar_wav(b: &[u8]) -> Option<Vec<u8>> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let u16_em = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]));
    let u32_em = |i: usize| {
        b.get(i..i + 4)
            .map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]))
    };
    let (mut formato, mut canais, mut taxa, mut bits) = (0u16, 0u16, 0u32, 0u16);
    let mut dados: Option<&[u8]> = None;
    let mut pos = 12;
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let tam = u32_em(pos + 4)? as usize;
        let ini = pos + 8;
        let fim = ini.saturating_add(tam).min(b.len());
        if id == b"fmt " {
            formato = u16_em(ini)?;
            canais = u16_em(ini + 2)?;
            taxa = u32_em(ini + 4)?;
            bits = u16_em(ini + 14)?;
        } else if id == b"data" {
            dados = Some(&b[ini..fim]);
            break;
        }
        pos = ini.saturating_add(tam + (tam & 1));
    }
    let dados = dados?;
    if canais != 1 || taxa == 0 {
        return None;
    }
    let amostras: Vec<f32> = match (formato, bits) {
        (1, 16) => dados
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
            .collect(),
        (3, 32) => dados
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect(),
        _ => return None,
    };
    let pico = amostras.iter().fold(0f32, |m, x| m.max(x.abs()));
    if pico < 1e-4 {
        return None;
    }
    let ganho = (0.9 / pico).min(16.0);
    if formato == 1 && ganho < 1.05 {
        return None;
    }
    let mut saida = Vec::with_capacity(44 + amostras.len() * 2);
    let tam_dados = (amostras.len() * 2) as u32;
    saida.extend_from_slice(b"RIFF");
    saida.extend_from_slice(&(36 + tam_dados).to_le_bytes());
    saida.extend_from_slice(b"WAVEfmt ");
    saida.extend_from_slice(&16u32.to_le_bytes());
    saida.extend_from_slice(&1u16.to_le_bytes());
    saida.extend_from_slice(&1u16.to_le_bytes());
    saida.extend_from_slice(&taxa.to_le_bytes());
    saida.extend_from_slice(&(taxa * 2).to_le_bytes());
    saida.extend_from_slice(&2u16.to_le_bytes());
    saida.extend_from_slice(&16u16.to_le_bytes());
    saida.extend_from_slice(b"data");
    saida.extend_from_slice(&tam_dados.to_le_bytes());
    for a in amostras {
        let v = (a * ganho * 32767.0).clamp(-32768.0, 32767.0) as i16;
        saida.extend_from_slice(&v.to_le_bytes());
    }
    Some(saida)
}

fn voz_do_sistema(texto: &str) {
    #[cfg(windows)]
    let cmd = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .env("JARVIS_FALA", texto)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    #[cfg(target_os = "macos")]
    let cmd = Command::new("say")
        .arg(texto)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let cmd = Command::new("espeak-ng")
        .args(["-v", "pt-br", "--"])
        .arg(texto)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    // Sem voz instalada o texto já apareceu na tela: não é erro grave.
    let _ = cmd;
}

/// Escreve na tela e, se `voz` for true, fala. Só volta quando termina de falar
/// (assim o microfone não escuta a própria IA).
pub fn falar(texto: &str, voz: bool) {
    println!("IA: {texto}");
    if !voz {
        return;
    }
    let (motor, motivos) = voz_neural(texto);
    let motor = match motor {
        Some(m) => m,
        None => {
            voz_do_sistema(texto);
            "sistema (voz robótica do Windows)"
        }
    };
    for m in &motivos {
        println!("   [voz] {m}");
    }
    println!("   [voz usada: {motor}]");
}

#[cfg(test)]
mod testes_wav {
    use super::*;

    fn wav16(amostras: &[i16]) -> Vec<u8> {
        let mut b = Vec::new();
        let n = (amostras.len() * 2) as u32;
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + n).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        for v in [1u16, 1] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&22050u32.to_le_bytes());
        b.extend_from_slice(&44100u32.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&n.to_le_bytes());
        for a in amostras {
            b.extend_from_slice(&a.to_le_bytes());
        }
        b
    }

    fn pico(b: &[u8]) -> i32 {
        b[44..]
            .chunks_exact(2)
            .map(|c| (i16::from_le_bytes([c[0], c[1]]) as i32).abs())
            .max()
            .unwrap()
    }

    #[test]
    fn audio_baixo_fica_alto() {
        let novo = normalizar_wav(&wav16(&[0, 1000, -2000, 500])).unwrap();
        let p = pico(&novo);
        assert!((29_000..=29_600).contains(&p), "{p}");
        assert_eq!(&novo[0..4], b"RIFF");
    }

    #[test]
    fn audio_ja_alto_nao_muda() {
        assert!(normalizar_wav(&wav16(&[0, 30_000, -29_000])).is_none());
    }

    #[test]
    fn silencio_e_lixo_sao_ignorados() {
        assert!(normalizar_wav(&wav16(&[0, 0, 0])).is_none());
        assert!(normalizar_wav(b"nao sou um wav").is_none());
        assert!(normalizar_wav(&[]).is_none());
    }

    #[test]
    fn converte_decimal_de_32_bits() {
        let mut b = wav16(&[0, 0]);
        // troca para formato 3 (float) de 32 bits, com amostras 0.1 e -0.2
        b[20..22].copy_from_slice(&3u16.to_le_bytes());
        b[34..36].copy_from_slice(&32u16.to_le_bytes());
        b.truncate(44);
        let dados: Vec<u8> = [0.1f32, -0.2]
            .iter()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        b[40..44].copy_from_slice(&(dados.len() as u32).to_le_bytes());
        b.extend(dados);
        let novo = normalizar_wav(&b).unwrap();
        let p = pico(&novo);
        assert!((29_000..=29_600).contains(&p), "{p}");
    }
}

#[cfg(all(test, unix))]
mod testes {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn piper_recebe_o_texto_e_gera_o_wav() {
        let base = std::env::temp_dir().join(format!("jarvis_piper_{}", std::process::id()));
        let pasta = base.join("piper");
        fs::create_dir_all(&pasta).unwrap();
        fs::write(pasta.join("pt_BR-faber-medium.onnx"), "modelo").unwrap();
        fs::write(pasta.join("pt_BR-faber-medium.onnx.json"), "{}").unwrap();
        // programa falso: grava o que recebeu na entrada dentro do arquivo de saída
        let script = r#"#!/bin/sh
saida=""
while [ $# -gt 0 ]; do
  case "$1" in
    --output_file) saida="$2"; shift;;
  esac
  shift
done
cat > "$saida"
"#;
        let exe = pasta.join("piper");
        fs::write(&exe, script).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();

        let p = Piper::localizar(&base).expect("deve achar piper e voz");
        assert!(p.modelo.to_string_lossy().ends_with("faber-medium.onnx"));
        let wav = base.join("saida.wav");
        p.sintetizar("Bom dia, Ezequiel!\nO que vamos fazer?", &wav)
            .unwrap();
        assert_eq!(
            fs::read_to_string(&wav).unwrap(),
            "Bom dia, Ezequiel! O que vamos fazer?\n"
        );

        fs::write(&exe, "#!/bin/sh\nexit 1\n").unwrap();
        assert!(p.sintetizar("oi", &base.join("outro.wav")).is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn kokoro_recebe_texto_voz_e_modelo() {
        let base = std::env::temp_dir().join(format!("jarvis_kokoro_{}", std::process::id()));
        let pasta = base.join("kokoro");
        let modelo = pasta.join("kokoro-multi-lang-v1_0");
        fs::create_dir_all(modelo.join("espeak-ng-data")).unwrap();
        for f in [
            "model.onnx",
            "voices.bin",
            "tokens.txt",
            "lexicon-us-en.txt",
        ] {
            fs::write(modelo.join(f), "x").unwrap();
        }
        // programa falso: confere as opções e grava texto e voz no arquivo de saída
        let script = r#"#!/bin/sh
saida=""; sid=""; ok=0
for a in "$@"; do
  case "$a" in
    --output-filename=*) saida="${a#--output-filename=}";;
    --sid=*) sid="${a#--sid=}";;
    --kokoro-model=*) [ -f "${a#--kokoro-model=}" ] && ok=1;;
  esac
  ultimo="$a"
done
[ "$ok" = 1 ] || exit 2
echo "sid=$sid texto=$ultimo" > "$saida"
"#;
        let exe = pasta.join("sherpa-onnx-offline-tts");
        fs::write(&exe, script).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();

        let k = Kokoro::localizar(&pasta).expect("deve achar programa e modelo");
        let wav = base.join("saida.wav");
        k.sintetizar("Bom dia, senhor.", &wav).unwrap();
        assert_eq!(
            fs::read_to_string(&wav).unwrap(),
            "sid=42 texto=Bom dia, senhor.\n"
        );

        fs::write(pasta.join("voz.txt"), "43\n").unwrap();
        let k = Kokoro::localizar(&pasta).unwrap();
        k.sintetizar("oi", &wav).unwrap();
        assert!(fs::read_to_string(&wav).unwrap().starts_with("sid=43"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn kokoro_sem_modelo_nao_acha() {
        let base = std::env::temp_dir().join(format!("jarvis_kokoro2_{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        fs::write(base.join("sherpa-onnx-offline-tts"), "x").unwrap();
        assert!(Kokoro::localizar(&base).is_none());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn sem_pasta_nao_acha() {
        assert!(Piper::localizar(Path::new("/nao/existe")).is_none());
    }
}

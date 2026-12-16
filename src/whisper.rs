//! Reconhecimento de voz com o Whisper (whisper.cpp), 100% offline.
//! Usa o programa `whisper-cli` que fica na pasta `whisper` do projeto.

use crate::audio::escrever_wav;
use crate::{normalizar, Res};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Whisper {
    exe: PathBuf,
    modelo: PathBuf,
}

/// Frases que o Whisper inventa quando só ouve ruído.
const INVENCOES: [&str; 8] = [
    "obrigado",
    "obrigada",
    "obrigado por assistir",
    "tchau",
    "tchau tchau",
    "legendas pela comunidade amara org",
    "ate a proxima",
    "musica",
];

fn achar(pasta: &Path, prof: u32, serve: &dyn Fn(&Path) -> bool, saida: &mut Vec<PathBuf>) {
    if prof == 0 {
        return;
    }
    let Ok(lista) = fs::read_dir(pasta) else {
        return;
    };
    for item in lista.flatten() {
        let p = item.path();
        if p.is_dir() {
            achar(&p, prof - 1, serve, saida);
        } else if serve(&p) {
            saida.push(p);
        }
    }
}

fn nome(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// O programa fica em qualquer subpasta de `whisper` (o zip cria uma pasta "Release").
pub fn procurar_exe(pasta: &Path) -> Option<PathBuf> {
    let mut v = Vec::new();
    achar(
        pasta,
        3,
        &|p| matches!(nome(p).as_str(), "whisper-cli.exe" | "whisper-cli"),
        &mut v,
    );
    v.into_iter().next()
}

/// Se houver mais de um modelo ggml-*.bin, usa o maior (o mais preciso).
pub fn procurar_modelo(pasta: &Path) -> Option<PathBuf> {
    let mut v = Vec::new();
    achar(
        pasta,
        2,
        &|p| {
            let n = nome(p);
            n.starts_with("ggml-") && n.ends_with(".bin")
        },
        &mut v,
    );
    v.into_iter()
        .max_by_key(|p| fs::metadata(p).map(|m| m.len()).unwrap_or(0))
}

/// Tira marcações como [BLANK_AUDIO] e (música) e descarta invenções do Whisper.
pub fn limpar(texto: &str, dica: &str) -> String {
    let mut saida = String::new();
    let mut fundo = 0;
    for c in texto.chars() {
        match c {
            '[' | '(' => fundo += 1,
            ']' | ')' if fundo > 0 => fundo -= 1,
            _ if fundo == 0 => saida.push(c),
            _ => {}
        }
    }
    let limpo = saida.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = normalizar(&limpo);
    // sem fala, o Whisper às vezes repete a dica que recebeu
    let eco = !n.is_empty() && normalizar(dica).contains(&n);
    if n.is_empty() || INVENCOES.contains(&n.as_str()) || eco {
        return String::new();
    }
    limpo
}

impl Whisper {
    pub fn localizar(raiz: &Path) -> Res<Self> {
        let pasta = raiz.join("whisper");
        let exe = procurar_exe(&pasta).ok_or_else(|| {
            format!(
                "não achei o whisper-cli.exe dentro de {}. Veja o README (passo do Whisper).",
                pasta.display()
            )
        })?;
        let modelo = procurar_modelo(&pasta).ok_or_else(|| {
            format!(
                "não achei o modelo (arquivo ggml-*.bin) dentro de {}. Veja o README.",
                pasta.display()
            )
        })?;
        Ok(Whisper { exe, modelo })
    }

    pub fn descricao(&self) -> String {
        nome(&self.modelo)
    }

    /// `amostras`: áudio mono de 16 kHz. `dica`: nomes que ele deve esperar ouvir.
    pub fn transcrever(&self, amostras: &[i16], dica: &str) -> Res<String> {
        let wav = std::env::temp_dir().join(format!("jarvis_{}.wav", std::process::id()));
        escrever_wav(&wav, amostras, 16_000)?;
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().min(8))
            .unwrap_or(4);
        let saida = Command::new(&self.exe)
            .arg("-m")
            .arg(&self.modelo)
            .arg("-f")
            .arg(&wav)
            .args(["-l", "pt", "-nt", "-np", "-bs", "1", "-t"])
            .arg(threads.to_string())
            .arg("--prompt")
            .arg(dica)
            .output()?;
        let _ = fs::remove_file(&wav);
        if !saida.status.success() {
            let erro = String::from_utf8_lossy(&saida.stderr);
            let fim: Vec<&str> = erro.lines().rev().take(4).collect();
            return Err(format!("o whisper falhou: {}", fim.join(" | ")).into());
        }
        Ok(limpar(&String::from_utf8_lossy(&saida.stdout), dica))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn limpa_marcacoes() {
        assert_eq!(
            limpar(" Abre o YouTube. [BLANK_AUDIO]\n", ""),
            "Abre o YouTube."
        );
        assert_eq!(limpar("[Música]", ""), "");
        assert_eq!(limpar("(risos) fecha o telegram", ""), "fecha o telegram");
    }

    #[test]
    fn descarta_invencoes_e_eco_da_dica() {
        assert_eq!(limpar("Obrigado.", ""), "");
        assert_eq!(limpar("Legendas pela comunidade Amara.org", ""), "");
        let dica = "Computador. YouTube, Steam, OBS Studio.";
        assert_eq!(limpar("YouTube, Steam", dica), "");
        assert_eq!(
            limpar("Computador, abre o Steam", dica),
            "Computador, abre o Steam"
        );
    }

    #[cfg(unix)]
    #[test]
    fn chama_o_programa_com_wav_valido() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("jarvis_f_{}", std::process::id()));
        let pasta = base.join("whisper");
        fs::create_dir_all(&pasta).unwrap();
        fs::write(pasta.join("ggml-small.bin"), "modelo").unwrap();
        // programa falso: confere os argumentos e o WAV, e responde como o whisper-cli
        let script = r#"#!/bin/sh
modelo=""; arq=""; lang=""; prompt=""
while [ $# -gt 0 ]; do
  case "$1" in
    -m) modelo="$2"; shift;;
    -f) arq="$2"; shift;;
    -l) lang="$2"; shift;;
    --prompt) prompt="$2"; shift;;
  esac
  shift
done
[ -f "$modelo" ] || { echo "sem modelo" >&2; exit 2; }
[ "$(head -c4 "$arq")" = "RIFF" ] || { echo "wav invalido" >&2; exit 3; }
[ "$lang" = "pt" ] || { echo "idioma errado" >&2; exit 4; }
echo " Abre o YouTube. [BLANK_AUDIO]"
echo "dica=$prompt" >&2
"#;
        let exe = pasta.join("whisper-cli");
        fs::write(&exe, script).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();

        let w = Whisper::localizar(&base).unwrap();
        let texto = w
            .transcrever(&[100i16; 16_000], "Computador. YouTube")
            .unwrap();
        assert_eq!(texto, "Abre o YouTube.");

        fs::write(&exe, "#!/bin/sh\necho quebrou >&2\nexit 1\n").unwrap();
        let erro = w.transcrever(&[0i16; 100], "").unwrap_err().to_string();
        assert!(erro.contains("quebrou"), "{erro}");
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn acha_programa_e_maior_modelo() {
        let base = std::env::temp_dir().join(format!("jarvis_w_{}", std::process::id()));
        let sub = base.join("Release");
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join("whisper-cli.exe"), "x").unwrap();
        fs::write(base.join("ggml-base.bin"), "12").unwrap();
        fs::write(base.join("ggml-small.bin"), "123456").unwrap();
        fs::write(base.join("outro.bin"), "1234567890").unwrap();
        assert_eq!(procurar_exe(&base).unwrap(), sub.join("whisper-cli.exe"));
        assert_eq!(procurar_modelo(&base).unwrap(), base.join("ggml-small.bin"));
        fs::remove_dir_all(base).unwrap();
    }
}

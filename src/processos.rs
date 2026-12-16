//! Fechar programas que estão abertos.
//! Só fecha o que for parecido com o nome pedido e nunca mexe em processos do sistema.

use crate::apps::pontuar;
use crate::{normalizar, Res};
use std::path::Path;
use std::process::Command;
use std::{thread, time::Duration};

#[derive(Debug, Clone)]
pub struct Proc {
    /// Nome do executável (ex.: Telegram.exe)
    pub imagem: String,
    /// Título da janela, ou "N/A"
    pub titulo: String,
}

/// Nunca são fechados, mesmo que o nome combine.
const PROTEGIDOS: [&str; 24] = [
    "system",
    "idle",
    "registry",
    "smss",
    "csrss",
    "wininit",
    "winlogon",
    "services",
    "lsass",
    "svchost",
    "dwm",
    "explorer",
    "conhost",
    "systemd",
    "init",
    "jarvis",
    "ouvir",
    "cmd",
    "powershell",
    "pwsh",
    "windowsterminal",
    "openconsole",
    "taskmgr",
    "sihost",
];

const MINIMO: f64 = 0.8;

/// Programas cujo título de janela mostra OUTRA coisa (aba aberta, conversa...).
/// Para eles só vale o nome do programa; senão "fechar PowerOn" fecharia o navegador
/// que tem uma aba chamada PowerOn.
const TITULO_NAO_VALE: [&str; 10] = [
    "brave", "chrome", "msedge", "firefox", "opera", "vivaldi", "iexplore", "claude", "code",
    "explorer",
];

#[derive(Debug, PartialEq)]
pub enum Alvo {
    Um(String),
    Varios(Vec<String>),
    Nenhum,
}

fn nome_base(imagem: &str) -> String {
    Path::new(imagem)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| imagem.to_string())
}

pub fn escolher(consulta: &str, procs: &[Proc]) -> Alvo {
    let mut ranking: Vec<(f64, f64, &str)> = Vec::new();
    for p in procs {
        let base = nome_base(&p.imagem);
        if PROTEGIDOS.contains(&normalizar(&base).as_str()) {
            continue;
        }
        let por_nome = pontuar(consulta, &base);
        let mut total = por_nome;
        let usa_titulo = !TITULO_NAO_VALE.contains(&normalizar(&base).as_str());
        if usa_titulo && p.titulo != "N/A" && !p.titulo.is_empty() {
            total = total.max(pontuar(consulta, &p.titulo));
        }
        if total >= MINIMO {
            ranking.push((total, por_nome, &p.imagem));
        }
    }
    // melhor pontuação primeiro; em empate, quem tem o nome do arquivo mais parecido
    ranking.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.total_cmp(&a.1)));
    let Some(&(topo, nome_topo, melhor)) = ranking.first() else {
        return Alvo::Nenhum;
    };
    let mut iguais: Vec<String> = Vec::new();
    for (t, n, img) in &ranking {
        let empate = (topo - t).abs() < 1e-9 && (nome_topo - n).abs() < 1e-9;
        if empate && !iguais.iter().any(|x| x.eq_ignore_ascii_case(img)) {
            iguais.push(img.to_string());
        }
    }
    if iguais.len() > 1 {
        Alvo::Varios(iguais.into_iter().take(4).collect())
    } else {
        Alvo::Um(melhor.to_string())
    }
}

pub fn nome_amigavel(imagem: &str) -> String {
    nome_base(imagem)
}

/// "a","b" -> ["a","b"] (formato CSV do tasklist)
#[cfg_attr(not(windows), allow(dead_code))]
fn campos_csv(linha: &str) -> Vec<String> {
    linha
        .trim()
        .trim_start_matches('"')
        .trim_end_matches('"')
        .split("\",\"")
        .map(String::from)
        .collect()
}

#[cfg(windows)]
pub fn listar() -> Res<Vec<Proc>> {
    let saida = Command::new("tasklist")
        .args(["/V", "/FO", "CSV", "/NH"])
        .output()?;
    let texto = String::from_utf8_lossy(&saida.stdout);
    Ok(texto
        .lines()
        .filter_map(|l| {
            let c = campos_csv(l);
            (c.len() >= 9).then(|| Proc {
                imagem: c[0].clone(),
                titulo: c[8].clone(),
            })
        })
        .collect())
}

#[cfg(not(windows))]
pub fn listar() -> Res<Vec<Proc>> {
    let saida = Command::new("ps").args(["-A", "-o", "comm="]).output()?;
    let texto = String::from_utf8_lossy(&saida.stdout);
    Ok(texto
        .lines()
        .filter_map(|l| {
            let nome = Path::new(l.trim())
                .file_name()?
                .to_string_lossy()
                .into_owned();
            Some(Proc {
                imagem: nome,
                titulo: "N/A".into(),
            })
        })
        .collect())
}

fn rodando(imagem: &str) -> bool {
    #[cfg(windows)]
    {
        let filtro = format!("IMAGENAME eq {imagem}");
        Command::new("tasklist")
            .args(["/FI", &filtro, "/NH", "/FO", "CSV"])
            .output()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .to_lowercase()
                    .contains(&imagem.to_lowercase())
            })
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        Command::new("pgrep")
            .args(["-x", imagem])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
}

fn encerrar(imagem: &str, forcar: bool) -> Res<()> {
    #[cfg(windows)]
    {
        let mut c = Command::new("taskkill");
        if forcar {
            c.arg("/F");
        }
        c.args(["/IM", imagem]).output()?;
    }
    #[cfg(not(windows))]
    {
        let mut c = Command::new("pkill");
        if forcar {
            c.arg("-9");
        }
        c.args(["-x", imagem]).output()?;
    }
    Ok(())
}

/// Pede para o programa fechar. Se ele continuar aberto (ex.: escondido na
/// bandeja), pergunta antes de forçar. Devolve true se ele fechou.
pub fn fechar(imagem: &str, confirmar: impl Fn(&str) -> bool) -> Res<bool> {
    encerrar(imagem, false)?;
    for _ in 0..6 {
        thread::sleep(Duration::from_millis(500));
        if !rodando(imagem) {
            return Ok(true);
        }
    }
    let pergunta = format!(
        "{} continua aberto (talvez na bandeja). Forçar o fechamento? Dados não salvos podem se perder.",
        nome_base(imagem)
    );
    if confirmar(&pergunta) {
        encerrar(imagem, true)?;
        thread::sleep(Duration::from_millis(500));
        return Ok(!rodando(imagem));
    }
    Ok(false)
}

#[cfg(test)]
mod testes {
    #[test]
    fn titulo_de_aba_nao_fecha_o_navegador() {
        let procs = vec![
            super::Proc {
                imagem: "brave.exe".into(),
                titulo: "PowerOn Remote - Brave".into(),
            },
            super::Proc {
                imagem: "claude.exe".into(),
                titulo: "PowerOn Remote".into(),
            },
        ];
        assert_eq!(
            super::escolher("poweron remote", &procs),
            super::Alvo::Nenhum
        );
    }

    use super::*;

    fn p(imagem: &str, titulo: &str) -> Proc {
        Proc {
            imagem: imagem.into(),
            titulo: titulo.into(),
        }
    }

    #[test]
    fn acha_pelo_nome_do_arquivo() {
        let v = [
            p("Telegram.exe", "N/A"),
            p("chrome.exe", "Google Chrome"),
            p("svchost.exe", "N/A"),
        ];
        assert_eq!(escolher("telegram", &v), Alvo::Um("Telegram.exe".into()));
        assert_eq!(escolher("telegrama", &v), Alvo::Um("Telegram.exe".into()));
    }

    #[test]
    fn acha_pelo_titulo_da_janela() {
        let v = [
            p("obs64.exe", "OBS 30.2 - Perfil: Sem título"),
            p("notepad.exe", "a.txt - Bloco de Notas"),
        ];
        assert_eq!(escolher("obs", &v), Alvo::Um("obs64.exe".into()));
        assert_eq!(
            escolher("bloco de notas", &v),
            Alvo::Um("notepad.exe".into())
        );
    }

    #[test]
    fn nunca_fecha_o_sistema() {
        let v = [
            p("explorer.exe", "Gerenciador"),
            p("svchost.exe", "N/A"),
            p("cmd.exe", "cmd"),
        ];
        for q in ["explorer", "svchost", "cmd", "gerenciador"] {
            assert_eq!(escolher(q, &v), Alvo::Nenhum, "{q}");
        }
    }

    #[test]
    fn nao_inventa() {
        let v = [p("Telegram.exe", "N/A")];
        assert_eq!(escolher("photoshop", &v), Alvo::Nenhum);
    }

    #[test]
    fn nome_do_arquivo_desempata() {
        let v = [p("steam.exe", "Steam"), p("steamwebhelper.exe", "Steam")];
        assert_eq!(escolher("steam", &v), Alvo::Um("steam.exe".into()));
    }

    #[test]
    fn le_csv_do_tasklist() {
        let l = "\"Telegram.exe\",\"1234\",\"Console\",\"1\",\"90.000 K\",\"Running\",\"PC\\Eu\",\"0:00:10\",\"Telegram, bobagem\"";
        let c = campos_csv(l);
        assert_eq!(c.len(), 9);
        assert_eq!(c[0], "Telegram.exe");
        assert_eq!(c[8], "Telegram, bobagem");
    }

    #[cfg(unix)]
    #[test]
    fn fecha_um_processo_de_verdade() {
        let pasta = std::env::temp_dir().join(format!("jarvis_p_{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let exe = pasta.join("jarvisalvo");
        std::fs::copy("/bin/sleep", &exe).unwrap();
        let mut filho = Command::new(&exe).arg("300").spawn().unwrap();
        // Recolhe o status assim que ele morrer, para não ficar zumbi.
        let espera = thread::spawn(move || filho.wait());
        thread::sleep(Duration::from_millis(300));

        let procs = listar().unwrap();
        assert_eq!(
            escolher("jarvisalvo", &procs),
            Alvo::Um("jarvisalvo".into())
        );
        assert!(fechar("jarvisalvo", |_| false).unwrap());
        espera.join().unwrap().unwrap();
        std::fs::remove_dir_all(pasta).unwrap();
    }
}

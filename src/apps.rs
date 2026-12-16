//! Descobre os programas instalados (atalhos) e os sites do usuário e abre
//! o que for pedido. Só abre itens do catálogo: nunca roda a frase como comando.

use crate::normalizar;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug)]
pub struct Entrada {
    pub nome: String,
    /// Caminho do atalho ou endereço https://
    pub alvo: String,
}

/// apelido (normalizado) -> nome da entrada
pub type Apelidos = BTreeMap<String, String>;

const PREFIXOS: [&str; 10] = [
    "quero", "pode", "podia", "preciso", "por", "favor", "me", "ia", "voce", "vamos",
];
const VERBOS: [&str; 20] = [
    "abrir", "abre", "abra", "abri", "abriu", "abro", "abram", "abrem", "abrindo", "iniciar",
    "inicia", "inicie", "executar", "executa", "execute", "acessar", "acessa", "acesse", "lancar",
    "lanca",
];
const SOBRA: [&str; 17] = [
    "o",
    "a",
    "os",
    "as",
    "um",
    "uma",
    "meu",
    "minha",
    "app",
    "aplicativo",
    "programa",
    "site",
    "do",
    "da",
    "pra",
    "para",
    "pagina",
];
const MINIMO: f64 = 0.7;
/// Abaixo disto o Jarvis pergunta antes de abrir ("river" não é "Driver Booster").
const CONFIANTE: f64 = 0.75;

fn palavras(texto: &str) -> Vec<String> {
    normalizar(texto)
        .split_whitespace()
        .filter(|p| !SOBRA.contains(p))
        .map(String::from)
        .collect()
}

const FECHAR: [&str; 12] = [
    "fechar",
    "fecha",
    "feche",
    "fecho",
    "fechou",
    "fechem",
    "encerrar",
    "encerra",
    "encerre",
    "finalizar",
    "finaliza",
    "finalize",
];

/// "abre o steam" -> Some("steam"). Outras frases -> None.
pub fn extrair_alvo(frase: &str) -> Option<String> {
    extrair(frase, &VERBOS)
}

/// "fecha o telegram" -> Some("telegram")
pub fn extrair_fechar(frase: &str) -> Option<String> {
    extrair(frase, &FECHAR)
}

/// Distância de edição entre duas palavras.
pub fn levenshtein(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut anterior: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut atual = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let custo = usize::from(ca != cb);
            atual.push(
                (anterior[j] + custo)
                    .min(anterior[j + 1] + 1)
                    .min(atual[j] + 1),
            );
        }
        anterior = atual;
    }
    anterior[b.len()]
}

/// "fichar", "fishar", "fexar" -> o Whisper errou o "fechar". Só vale para o verbo
/// fechar e só para palavras que começam com F, para não confundir com nomes de programas.
fn parece_fechar(w: &str) -> bool {
    (5..=7).contains(&w.len())
        && w.starts_with('f')
        && ["fechar", "fecha", "feche"]
            .iter()
            .any(|v| levenshtein(w, v) <= 2)
}

fn extrair(frase: &str, verbos: &[&str]) -> Option<String> {
    let texto = normalizar(frase);
    let p: Vec<&str> = texto.split_whitespace().collect();
    // o verbo pode vir no começo ("abre o steam") ou no fim ("steam, abrir")
    let fechando = verbos.contains(&"fechar");
    let i = p
        .iter()
        .position(|w| verbos.contains(w) || (fechando && parece_fechar(w)))?;
    let resto: Vec<&str> = p[i + 1..]
        .iter()
        .chain(p[..i].iter())
        .filter(|w| {
            !PREFIXOS.contains(w) && !VERBOS.contains(w) && !FECHAR.contains(w) && !parece_fechar(w)
        })
        .copied()
        .collect();
    let limpo = palavras(&resto.join(" ")).join(" ");
    (!limpo.is_empty()).then_some(limpo)
}

fn trigramas(s: &str) -> HashSet<String> {
    let letras: Vec<char> = format!("^{s}$").chars().collect();
    letras.windows(3).map(|g| g.iter().collect()).collect()
}

fn dice(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    let (x, y) = (trigramas(a), trigramas(b));
    2.0 * x.intersection(&y).count() as f64 / (x.len() + y.len()) as f64
}

/// 0.0 a 1.0: quanto o pedido se parece com o nome (tolera erros de fala).
/// Programa cujo nome (primeira palavra, 5+ letras) aparece DENTRO da frase, mesmo
/// colado ("FlashPowerOne" -> PowerOn Remote). Serve só para sugerir, nunca para agir.
pub fn adivinhar<'a>(frase: &str, catalogo: &'a [Entrada]) -> Option<&'a Entrada> {
    const GENERICAS: [&str; 8] = [
        "windows",
        "microsoft",
        "google",
        "remote",
        "desktop",
        "update",
        "system",
        "install",
    ];
    let colado: String = normalizar(frase).split_whitespace().collect();
    catalogo
        .iter()
        .filter(|e| !e.alvo.starts_with("http"))
        .filter_map(|e| {
            let primeira = palavras(&e.nome).into_iter().next()?;
            (primeira.len() >= 5
                && !GENERICAS.contains(&primeira.as_str())
                && colado.contains(&primeira))
            .then_some((primeira.len(), e))
        })
        .max_by_key(|(tam, _)| *tam)
        .map(|(_, e)| e)
}

/// Melhor palpite para uma frase sem verbo: nome colado dentro da frase ou parecido (60%+).
pub fn sugestao<'a>(frase: &str, catalogo: &'a [Entrada]) -> Option<&'a Entrada> {
    if let Some(e) = adivinhar(frase, catalogo) {
        return Some(e);
    }
    let consulta = palavras(frase).join(" ");
    catalogo
        .iter()
        .filter(|e| !e.alvo.starts_with("http"))
        .map(|e| (pontuar(&consulta, &e.nome), e))
        .filter(|(s, _)| *s >= 0.6)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, e)| e)
}

pub fn pontuar(consulta: &str, nome: &str) -> f64 {
    let (q, n) = (palavras(consulta), palavras(nome));
    if q.is_empty() || n.is_empty() {
        return 0.0;
    }
    let por_palavra = q
        .iter()
        .map(|t| n.iter().map(|u| dice(t, u)).fold(0.0, f64::max))
        .sum::<f64>()
        / q.len() as f64;
    por_palavra.max(dice(&q.join(" "), &n.join(" ")))
}

pub enum Busca<'a> {
    Achou(&'a Entrada),
    /// Parecido, mas não o bastante para agir sozinho: precisa de confirmação.
    Parecido(&'a Entrada),
    Duvida(Vec<&'a Entrada>),
    Nada,
}

pub fn buscar<'a>(consulta: &str, catalogo: &'a [Entrada], apelidos: &Apelidos) -> Busca<'a> {
    if let Some(nome) = apelidos.get(&normalizar(consulta)) {
        if let Some(e) = catalogo.iter().find(|e| &e.nome == nome) {
            return Busca::Achou(e);
        }
    }
    let mut ranking: Vec<(f64, &Entrada)> = catalogo
        .iter()
        .map(|e| (pontuar(consulta, &e.nome), e))
        .filter(|(s, _)| *s >= MINIMO)
        .collect();
    // melhor pontuação primeiro; em empate, o nome com menos palavras
    ranking.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then(palavras(&a.1.nome).len().cmp(&palavras(&b.1.nome).len()))
    });
    let Some(&(topo, melhor)) = ranking.first() else {
        return Busca::Nada;
    };
    let mut empatados: Vec<&Entrada> = ranking
        .iter()
        .take_while(|(s, e)| {
            (topo - s).abs() < 1e-9 && palavras(&e.nome).len() == palavras(&melhor.nome).len()
        })
        .map(|(_, e)| *e)
        .take(4)
        .collect();
    // "YouTube" instalado e "youtube" do sites.json: é a mesma coisa, vale o primeiro
    let mut vistos = HashSet::new();
    empatados.retain(|e| vistos.insert(normalizar(&e.nome)));
    let mesmo_destino = empatados.iter().all(|e| e.alvo == melhor.alvo);
    if empatados.len() > 1 && !mesmo_destino {
        Busca::Duvida(empatados)
    } else if topo < CONFIANTE {
        Busca::Parecido(melhor)
    } else {
        Busca::Achou(melhor)
    }
}

/// Os `n` itens mais parecidos, mesmo que fracos (para o usuário escolher).
pub fn parecidos<'a>(consulta: &str, catalogo: &'a [Entrada], n: usize) -> Vec<&'a Entrada> {
    let mut v: Vec<(f64, &Entrada)> = catalogo
        .iter()
        .map(|e| (pontuar(consulta, &e.nome), e))
        .filter(|(s, _)| *s > 0.2)
        .collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.into_iter().take(n).map(|(_, e)| e).collect()
}

pub fn abrir(e: &Entrada) -> std::io::Result<()> {
    #[cfg(windows)]
    let mut cmd = Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut cmd = Command::new("open");
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let mut cmd = if e.alvo.ends_with(".desktop") {
        let mut c = Command::new("gio");
        c.arg("launch");
        c
    } else {
        Command::new("xdg-open")
    };
    cmd.arg(&e.alvo).spawn().map(|_| ())
}

// ---------- descoberta ----------

fn varrer(pasta: &Path, exts: &[&str], prof: u32, saida: &mut Vec<PathBuf>) {
    if prof == 0 {
        return;
    }
    let Ok(lista) = fs::read_dir(pasta) else {
        return;
    };
    for item in lista.flatten() {
        let p = item.path();
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)
            .unwrap_or_default();
        if exts.contains(&ext.as_str()) {
            saida.push(p);
        } else if p.is_dir() {
            varrer(&p, exts, prof - 1, saida);
        }
    }
}

/// Nome mostrado ao usuário. None = não listar.
fn nome_de(arquivo: &Path) -> Option<String> {
    if arquivo.extension().is_some_and(|e| e == "desktop") {
        let texto = fs::read_to_string(arquivo).ok()?;
        if texto.lines().any(|l| l.trim() == "NoDisplay=true") {
            return None;
        }
        if let Some(n) = texto.lines().find_map(|l| l.strip_prefix("Name=")) {
            return Some(n.trim().to_string());
        }
    }
    arquivo.file_stem()?.to_str().map(String::from)
}

fn ignorar(nome: &str) -> bool {
    let n = normalizar(nome);
    // "Uninstall Steam" / "Desinstalar Steam" são atalhos de remoção e ficam de fora,
    // mas "Revo Uninstaller Pro" é um programa de verdade (a palavra é outra).
    let remocao = n
        .split_whitespace()
        .any(|p| matches!(p, "uninstall" | "desinstalar" | "desinstale"));
    remocao
        || ["leia-me", "leia me", "readme", "license"]
            .iter()
            .any(|x| n.contains(x))
}

pub fn entradas_de(pastas: &[PathBuf], exts: &[&str]) -> Vec<Entrada> {
    let mut arquivos = Vec::new();
    for p in pastas {
        varrer(p, exts, 4, &mut arquivos);
    }
    let mut vistos = HashSet::new();
    let mut saida = Vec::new();
    for a in arquivos {
        let Some(nome) = nome_de(&a).filter(|n| !ignorar(n)) else {
            continue;
        };
        if vistos.insert(normalizar(&nome)) {
            saida.push(Entrada {
                nome,
                alvo: a.to_string_lossy().into_owned(),
            });
        }
    }
    saida
}

fn var(chave: &str) -> Option<PathBuf> {
    std::env::var_os(chave).map(PathBuf::from)
}

/// Programas instalados: atalhos da Área de Trabalho e do Menu Iniciar (Windows).
pub fn escanear() -> Vec<Entrada> {
    let mut pastas: Vec<PathBuf> = Vec::new();
    let exts: &[&str];
    if cfg!(windows) {
        exts = &["lnk", "url"];
        if let Some(u) = var("USERPROFILE") {
            pastas.push(u.join("Desktop"));
            pastas.push(u.join("OneDrive").join("Desktop"));
            pastas.push(u.join("OneDrive").join("Área de Trabalho"));
        }
        if let Some(p) = var("PUBLIC") {
            pastas.push(p.join("Desktop"));
        }
        let menu = ["Microsoft", "Windows", "Start Menu", "Programs"];
        for base in [var("APPDATA"), var("ProgramData")].into_iter().flatten() {
            pastas.push(menu.iter().fold(base, |c, s| c.join(s)));
        }
    } else if cfg!(target_os = "macos") {
        exts = &["app"];
        pastas.push("/Applications".into());
        pastas.push("/System/Applications".into());
    } else {
        exts = &["desktop"];
        pastas.push("/usr/share/applications".into());
        pastas.push("/var/lib/flatpak/exports/share/applications".into());
        pastas.push("/var/lib/snapd/desktop/applications".into());
        if let Some(h) = var("HOME") {
            pastas.push(h.join(".local/share/applications"));
        }
    }
    let mut v = entradas_de(&pastas, exts);
    if cfg!(windows) {
        // Completa com a lista de aplicativos do Windows (fixados no Menu Iniciar,
        // apps da Microsoft Store, programas sem atalho nas pastas acima).
        let ja: HashSet<String> = v.iter().map(|e| normalizar(&e.nome)).collect();
        for e in apps_do_windows() {
            if !ja.contains(&normalizar(&e.nome)) {
                v.push(e);
            }
        }
    }
    v
}

/// Lê "Nome|AppID" (uma por linha) e monta as entradas `shell:AppsFolder\AppID`.
pub fn parse_apps_do_windows(texto: &str) -> Vec<Entrada> {
    let mut vistos = HashSet::new();
    texto
        .lines()
        .filter_map(|l| {
            let (nome, id) = l.trim().rsplit_once('|')?;
            let (nome, id) = (nome.trim(), id.trim());
            // só caracteres que um AppID de verdade usa: nada de espaço de comando, aspas etc.
            let id_ok = !id.is_empty()
                && id
                    .chars()
                    .all(|c| c.is_alphanumeric() || "!{}-_.\\:() ".contains(c));
            (!nome.is_empty() && id_ok && vistos.insert(normalizar(nome))).then(|| Entrada {
                nome: nome.to_string(),
                alvo: format!("shell:AppsFolder\\{id}"),
            })
        })
        .collect()
}

#[cfg(windows)]
fn apps_do_windows() -> Vec<Entrada> {
    let script = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; \
                  Get-StartApps | ForEach-Object { $_.Name + '|' + $_.AppID }";
    match Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
    {
        Ok(o) if o.status.success() => parse_apps_do_windows(&String::from_utf8_lossy(&o.stdout)),
        _ => Vec::new(),
    }
}

#[cfg(not(windows))]
fn apps_do_windows() -> Vec<Entrada> {
    Vec::new()
}

/// Sites do usuário (data/sites.json). Só aceita endereços http(s).
pub fn sites(caminho: &Path) -> Vec<Entrada> {
    let mapa: BTreeMap<String, String> = fs::read_to_string(caminho)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    mapa.into_iter()
        .filter(|(_, url)| url.starts_with("https://") || url.starts_with("http://"))
        .map(|(nome, alvo)| Entrada { nome, alvo })
        .collect()
}

/// Programas cadastrados à mão em data/programas.json: {"Revo": "C:\\caminho\\Revo.exe"}.
/// Só entram caminhos completos de .exe/.lnk/.bat que existem de verdade.
pub fn programas(caminho: &Path) -> Vec<Entrada> {
    let mapa: BTreeMap<String, String> = fs::read_to_string(caminho)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    mapa.into_iter()
        .filter(|(nome, alvo)| {
            let p = Path::new(alvo);
            let ext_ok = ["exe", "lnk", "bat"].iter().any(|e| {
                p.extension()
                    .is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case(e))
            });
            let ok = !nome.trim().is_empty() && p.is_absolute() && ext_ok && p.exists();
            if !ok {
                println!(
                    "Aviso: ignorei \"{nome}\" em programas.json (caminho inválido ou não existe)."
                );
            }
            ok
        })
        .map(|(nome, alvo)| Entrada { nome, alvo })
        .collect()
}

pub fn carregar_apelidos(caminho: &Path) -> Apelidos {
    fs::read_to_string(caminho)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn salvar_apelidos(caminho: &Path, a: &Apelidos) -> crate::Res<()> {
    let tmp = caminho.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(a)?)?;
    fs::rename(&tmp, caminho)?;
    Ok(())
}

#[cfg(test)]
mod testes {
    #[test]
    fn revo_uninstaller_nao_e_atalho_de_remocao() {
        assert!(!super::ignorar("Revo Uninstaller Pro"));
        assert!(!super::ignorar("IObit Uninstaller"));
        assert!(super::ignorar("Uninstall Steam"));
        assert!(super::ignorar("Desinstalar Telegram"));
        assert!(super::ignorar("Leia-me"));
    }

    #[test]
    fn le_apps_do_menu_iniciar() {
        let txt = "Revo Uninstaller Pro|{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}\\VS Revo Group\\Revo.exe\n\
                   WhatsApp|5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App\n\
                   Mau|evil & calc\n\
                   Revo Uninstaller Pro|{outro}\n\
                   sem separador\n";
        let v = super::parse_apps_do_windows(txt);
        let nomes: Vec<&str> = v.iter().map(|e| e.nome.as_str()).collect();
        assert_eq!(nomes, ["Revo Uninstaller Pro", "WhatsApp"]);
        assert!(v[1].alvo.starts_with("shell:AppsFolder\\5319275A"));
    }

    #[test]
    fn programas_manuais_so_aceita_caminho_real() {
        let dir = std::env::temp_dir().join(format!("jarvis_prog_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("revo.exe");
        std::fs::write(&exe, b"x").unwrap();
        let json = dir.join("programas.json");
        let texto = serde_json::json!({
            "Revo": exe.to_string_lossy(),
            "Falso": dir.join("nao_existe.exe").to_string_lossy(),
            "Perigo": dir.join("revo.exe.txt").to_string_lossy(),
            "Relativo": "revo.exe",
        });
        std::fs::write(&json, texto.to_string()).unwrap();
        let v = super::programas(&json);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].nome, "Revo");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parecido_demais_pede_confirmacao() {
        let cat = vec![super::Entrada {
            nome: "Driver Booster 14".into(),
            alvo: "C:\\d.lnk".into(),
        }];
        // "river" NÃO pode abrir o Driver Booster sozinho
        assert!(matches!(
            super::buscar("river", &cat, &super::Apelidos::new()),
            super::Busca::Parecido(_)
        ));
        // nome certo continua abrindo direto
        assert!(matches!(
            super::buscar("driver booster", &cat, &super::Apelidos::new()),
            super::Busca::Achou(_)
        ));
    }

    #[test]
    fn sugere_microsoft_store_para_stories() {
        let cat = vec![super::Entrada {
            nome: "Microsoft Store".into(),
            alvo: "C:\\s.lnk".into(),
        }];
        assert_eq!(
            super::sugestao("Microsoft Stories", &cat).map(|e| e.nome.as_str()),
            Some("Microsoft Store")
        );
    }

    #[test]
    fn variacoes_do_verbo_abrir_e_fechar() {
        for f in ["Abro o Word", "abram o Word", "abriu o Word"] {
            assert_eq!(extrair_alvo(f).as_deref(), Some("word"), "{f}");
        }
        assert_eq!(
            super::extrair_fechar("fechou o Word").as_deref(),
            Some("word")
        );
        assert_eq!(super::extrair_fechar("fecho Word").as_deref(), Some("word"));
    }

    #[test]
    fn verbo_fechar_mal_ouvido() {
        assert_eq!(
            super::extrair_fechar("Fichar PowerOn").as_deref(),
            Some("poweron")
        );
        assert_eq!(
            super::extrair_fechar("Fishar PowerOn").as_deref(),
            Some("poweron")
        );
        assert_eq!(
            super::extrair_fechar("Feche o PowerOne").as_deref(),
            Some("powerone")
        );
        // palavras comuns que começam com F não viram verbo
        assert_eq!(super::extrair_fechar("abrir firefox"), None);
        assert_eq!(super::extrair_fechar("fotos"), None);
    }

    #[test]
    fn adivinha_nome_colado() {
        let cat = vec![
            super::Entrada {
                nome: "PowerOn Remote".into(),
                alvo: "C:\\x.lnk".into(),
            },
            super::Entrada {
                nome: "Remote Desktop Connection".into(),
                alvo: "C:\\y.lnk".into(),
            },
        ];
        assert_eq!(
            super::adivinhar("FlashPowerOne", &cat).map(|e| e.nome.as_str()),
            Some("PowerOn Remote")
        );
        assert_eq!(
            super::adivinhar("FishArpower, bom", &cat).map(|e| e.nome.as_str()),
            None
        );
        // palavras genéricas sozinhas não sugerem nada
        assert_eq!(
            super::adivinhar("remote", &cat).map(|e| e.nome.as_str()),
            None
        );
    }

    use super::*;

    fn cat(nomes: &[&str]) -> Vec<Entrada> {
        nomes
            .iter()
            .map(|n| Entrada {
                nome: n.to_string(),
                alvo: format!("/x/{n}"),
            })
            .collect()
    }

    fn achou(consulta: &str, c: &[Entrada]) -> Option<String> {
        match buscar(consulta, c, &Apelidos::new()) {
            Busca::Achou(e) => Some(e.nome.clone()),
            _ => None,
        }
    }

    #[test]
    fn extrai_o_alvo() {
        assert_eq!(extrair_alvo("abre o steam").as_deref(), Some("steam"));
        assert_eq!(
            extrair_alvo("Por favor, abra o site do GitHub").as_deref(),
            Some("github")
        );
        assert_eq!(extrair_alvo("steam"), None);
        assert_eq!(
            extrair_alvo("Site, Pintura Schuster, Abrir").as_deref(),
            Some("pintura schuster")
        );
        assert_eq!(extrair_alvo("steam abrir").as_deref(), Some("steam"));
        assert_eq!(
            extrair_alvo("Abrir, Abrir, Stream").as_deref(),
            Some("stream")
        );
        assert_eq!(extrair_alvo("que horas são"), None);
        assert_eq!(extrair_alvo("abre"), None);
        assert_eq!(extrair_alvo("abre o"), None);
        assert_eq!(
            extrair_fechar("Fecha o Telegram").as_deref(),
            Some("telegram")
        );
        assert_eq!(
            extrair_fechar("pode fechar o programa obs").as_deref(),
            Some("obs")
        );
        assert_eq!(extrair_fechar("abre o telegram"), None);
        assert_eq!(extrair_alvo("fecha o telegram"), None);
    }

    #[test]
    fn acha_apps_pelo_nome() {
        let c = cat(&[
            "Steam",
            "OBS Studio",
            "qBittorrent",
            "Ezequiel Informática",
            "GitHub Desktop",
        ]);
        assert_eq!(achou("steam", &c).as_deref(), Some("Steam"));
        assert_eq!(achou("obs", &c).as_deref(), Some("OBS Studio"));
        assert_eq!(
            achou("ezequiel", &c).as_deref(),
            Some("Ezequiel Informática")
        );
        assert_eq!(
            achou("ezequiel informatica", &c).as_deref(),
            Some("Ezequiel Informática")
        );
        assert_eq!(achou("github", &c).as_deref(), Some("GitHub Desktop"));
        assert_eq!(achou("estim", &c), None);
    }

    #[test]
    fn tolera_erro_e_prefere_nome_curto() {
        let c = cat(&["Steam Link", "Steam", "Calculadora"]);
        assert_eq!(achou("steam", &c).as_deref(), Some("Steam"));
        assert_eq!(achou("calculdora", &c).as_deref(), Some("Calculadora"));
    }

    #[test]
    fn empate_vira_duvida() {
        let c = cat(&["Painel de Vendas", "Painel de Controle"]);
        assert!(matches!(
            buscar("painel", &c, &Apelidos::new()),
            Busca::Duvida(v) if v.len() == 2
        ));
    }

    #[test]
    fn varios_nomes_para_o_mesmo_site_nao_confundem() {
        let c = vec![
            Entrada {
                nome: "youtube".into(),
                alvo: "https://y".into(),
            },
            Entrada {
                nome: "iutubi".into(),
                alvo: "https://y".into(),
            },
        ];
        assert!(matches!(
            buscar("iutubi", &c, &Apelidos::new()),
            Busca::Achou(_)
        ));
        assert!(
            matches!(buscar("youtube", &c, &Apelidos::new()), Busca::Achou(e) if e.alvo == "https://y")
        );
    }

    #[test]
    fn app_e_site_com_o_mesmo_nome_nao_confundem() {
        let c = vec![
            Entrada {
                nome: "YouTube".into(),
                alvo: "C:/atalho/YouTube.lnk".into(),
            },
            Entrada {
                nome: "youtube".into(),
                alvo: "https://www.youtube.com".into(),
            },
        ];
        assert!(matches!(
            buscar("youtube", &c, &Apelidos::new()),
            Busca::Achou(e) if e.alvo.ends_with(".lnk")
        ));
    }

    #[test]
    fn apelido_tem_prioridade() {
        let c = cat(&["Steam", "OBS Studio"]);
        let mut a = Apelidos::new();
        a.insert("estima".into(), "Steam".into());
        assert!(matches!(buscar("estima", &c, &a), Busca::Achou(e) if e.nome == "Steam"));
    }

    #[test]
    fn varre_pastas_e_ignora_desinstalador() {
        let base = std::env::temp_dir().join(format!("jarvis_t_{}", std::process::id()));
        let sub = base.join("Menu").join("Steam");
        fs::create_dir_all(&sub).unwrap();
        for f in [
            "Steam/Steam.lnk",
            "Steam/Desinstalar Steam.lnk",
            "Leia.txt",
            "OBS Studio.lnk",
        ] {
            fs::write(base.join("Menu").join(f), "").unwrap();
        }
        let r = entradas_de(std::slice::from_ref(&base), &["lnk"]);
        let mut nomes: Vec<_> = r.iter().map(|e| e.nome.as_str()).collect();
        nomes.sort();
        assert_eq!(nomes, ["OBS Studio", "Steam"]);
        fs::remove_dir_all(base).unwrap();
    }
}

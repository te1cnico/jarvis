//! Controle do computador por voz: volume, mídia, janelas, teclas, pastas,
//! digitar e pesquisar.
//!
//! Segurança: a frase falada NUNCA vira comando de terminal. `interpretar`
//! transforma a frase em um `Comando` de uma lista fixa; `executar` só roda
//! scripts montados aqui dentro. O único texto livre (digitar / pesquisar) vai
//! por variável de ambiente ou como URL com tudo codificado (%XX), nunca
//! dentro do texto de um script.

use crate::normalizar;
use std::process::Command as Proc;

#[derive(Debug, Clone, PartialEq)]
pub enum Comando {
    VolumeMais,
    VolumeMenos,
    VolumeNivel(u32),
    Silenciar,
    PlayPause,
    Proxima,
    Anterior,
    Bloquear,
    Suspender,
    Reiniciar,
    CancelarDesligamento,
    CapturaDeTela,
    MostrarDesktop,
    TrocarJanela,
    MaximizarJanela,
    MinimizarJanela,
    FecharJanela,
    GerenciadorDeTarefas,
    Configuracoes,
    Calendario,
    Pasta(&'static str),
    Digitar(String),
    Pesquisar { site: Site, termo: String },
    Tecla(Tecla),
    Mouse(Mouse),
    IniciarDitado,
    PararDitado,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Site {
    Google,
    YouTube,
}

/// Mouse por voz: só estas ações, com frases exatas (clicar errado pode apagar coisas).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mouse {
    Clicar,
    CliqueDuplo,
    CliqueDireito,
    Mover(i32, i32),
    Centro,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tecla {
    Enter,
    Copiar,
    Colar,
    Desfazer,
    SelecionarTudo,
    Salvar,
    RolarBaixo,
    RolarCima,
    FecharAba,
    NovaAba,
    Atualizar,
}

// Códigos de tecla do Windows (virtual-key).
const CTRL: u8 = 0x11;
const SHIFT: u8 = 0x10;
const ALT: u8 = 0x12;
const WIN: u8 = 0x5B;

const ENCHIMENTO: [&str; 28] = [
    "abrir", "abre", "abra", "o", "a", "os", "as", "para", "pra", "por", "favor", "me", "mostrar",
    "mostra", "ir", "vai", "minha", "meu", "pasta", "de", "do", "da", "dos", "das", "quero", "ver",
    "jarvis", "agora",
];

fn sem_enchimento(n: &str) -> String {
    n.split_whitespace()
        .filter(|p| !ENCHIMENTO.contains(p))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Verdadeiro se a frase tem a expressão como palavras inteiras.
fn tem(n: &str, expressao: &str) -> bool {
    format!(" {n} ").contains(&format!(" {expressao} "))
}

fn tem_alguma(n: &str, expressoes: &[&str]) -> bool {
    expressoes.iter().any(|e| tem(n, e))
}

/// "play" sozinho (para não confundir com "abrir play store").
fn limpo_midia(n: &str) -> bool {
    sem_enchimento(n) == "play"
}

fn numero(n: &str) -> Option<u32> {
    n.split_whitespace()
        .filter_map(|p| p.parse::<u32>().ok())
        .find(|v| *v <= 100)
}

/// Texto depois do primeiro verbo da lista (preserva maiúsculas e acentos).
fn resto_apos_verbo(frase: &str, eh_verbo: impl Fn(&str) -> bool) -> Option<String> {
    let frase = frase.trim();
    let (primeira, resto) = frase.split_once(char::is_whitespace)?;
    if !eh_verbo(&normalizar(primeira)) {
        return None;
    }
    let resto = resto.trim().trim_end_matches(['.', '!', '?']).trim();
    if resto.is_empty() {
        None
    } else {
        Some(resto.to_string())
    }
}

fn pesquisa(frase: &str) -> Option<Comando> {
    // o Whisper escreve "pesquisas", "pesquisei"...: vale qualquer forma do verbo
    let resto = resto_apos_verbo(frase, |w| {
        ["pesquis", "procur", "busc"]
            .iter()
            .any(|v| w.starts_with(v))
    })?;
    let mut termo = normalizar(&resto);
    let mut site = Site::Google;
    for (sufixo, s) in [
        (" no youtube", Site::YouTube),
        (" no google", Site::Google),
        (" na internet", Site::Google),
    ] {
        if let Some(t) = termo.strip_suffix(sufixo) {
            termo = t.to_string();
            site = s;
        }
    }
    for (prefixo, s) in [
        ("no youtube ", Site::YouTube),
        ("no google ", Site::Google),
        ("na internet ", Site::Google),
    ] {
        if let Some(t) = termo.strip_prefix(prefixo) {
            termo = t.to_string();
            site = s;
        }
    }
    let termo = termo.trim().to_string();
    if termo.is_empty() {
        None
    } else {
        Some(Comando::Pesquisar { site, termo })
    }
}

/// Converte a frase (original, com acentos) em um comando de sistema, se for um.
pub fn interpretar(frase: &str) -> Option<Comando> {
    let n = normalizar(frase);
    if n.is_empty() {
        return None;
    }

    if let Some(texto) = resto_apos_verbo(frase, |w| {
        [
            "digite", "digita", "digitar", "escreva", "escreve", "escrever",
        ]
        .contains(&w)
    }) {
        return Some(Comando::Digitar(texto));
    }
    if let Some(c) = pesquisa(frase) {
        return Some(c);
    }

    // Volume
    if tem(&n, "volume") {
        if let Some(v) = numero(&n) {
            return Some(Comando::VolumeNivel(v));
        }
        if tem(&n, "maximo") {
            return Some(Comando::VolumeNivel(100));
        }
        if tem(&n, "minimo") {
            return Some(Comando::VolumeNivel(0));
        }
        if tem_alguma(
            &n,
            &[
                "aumentar", "aumenta", "aumente", "subir", "sobe", "suba", "mais",
            ],
        ) {
            return Some(Comando::VolumeMais);
        }
        if tem_alguma(
            &n,
            &[
                "diminuir", "diminui", "diminua", "abaixar", "abaixa", "baixar", "baixa", "baixe",
                "menos",
            ],
        ) {
            return Some(Comando::VolumeMenos);
        }
    }
    if tem_alguma(
        &n,
        &[
            "mudo",
            "silenciar",
            "silencia",
            "mutar",
            "desmutar",
            "silencio",
        ],
    ) || tem(&n, "tirar o som")
        || tem(&n, "ativar o som")
        || tem(&n, "voltar o som")
    {
        return Some(Comando::Silenciar);
    }

    // Mídia
    if tem_alguma(
        &n,
        &[
            "proxima musica",
            "proxima faixa",
            "pular musica",
            "passar musica",
        ],
    ) {
        return Some(Comando::Proxima);
    }
    if tem_alguma(&n, &["musica anterior", "faixa anterior", "voltar musica"]) {
        return Some(Comando::Anterior);
    }
    if limpo_midia(&n)
        || tem_alguma(
            &n,
            &[
                "pausar",
                "pausa",
                "pause",
                "dar play",
                "da play",
                "retomar",
                "despausar",
                "parar musica",
                "tocar musica",
                "continuar musica",
            ],
        )
    {
        return Some(Comando::PlayPause);
    }

    // Energia
    if tem_alguma(&n, &["cancelar"])
        && tem_alguma(
            &n,
            &[
                "desligamento",
                "reinicio",
                "reiniciar",
                "desligar",
                "reiniciamento",
            ],
        )
    {
        return Some(Comando::CancelarDesligamento);
    }
    if tem_alguma(&n, &["bloquear", "travar"])
        && tem_alguma(&n, &["computador", "pc", "tela", "maquina", "windows"])
    {
        return Some(Comando::Bloquear);
    }
    if tem_alguma(&n, &["suspender", "hibernar"]) || tem(&n, "modo de espera") {
        return Some(Comando::Suspender);
    }
    if tem(&n, "reiniciar") && tem_alguma(&n, &["computador", "pc", "maquina", "windows"]) {
        return Some(Comando::Reiniciar);
    }

    // Tela e janelas
    if tem_alguma(
        &n,
        &[
            "captura de tela",
            "print da tela",
            "tirar print",
            "screenshot",
            "printar",
        ],
    ) {
        return Some(Comando::CapturaDeTela);
    }
    if tem(&n, "minimizar tudo") || tem(&n, "mostrar desktop") {
        return Some(Comando::MostrarDesktop);
    }
    let limpo = sem_enchimento(&n);
    if limpo == "area trabalho" {
        return Some(Comando::MostrarDesktop);
    }
    if tem_alguma(
        &n,
        &[
            "trocar de janela",
            "proxima janela",
            "alternar janela",
            "trocar de programa",
            "trocar janela",
        ],
    ) {
        return Some(Comando::TrocarJanela);
    }
    if tem(&n, "maximizar") && tem_alguma(&n, &["janela", "tela"]) {
        return Some(Comando::MaximizarJanela);
    }
    if tem(&n, "minimizar") && tem(&n, "janela") {
        return Some(Comando::MinimizarJanela);
    }
    if matches!(
        limpo.as_str(),
        "fechar janela" | "fecha janela" | "fechar janela atual" | "fechar esta janela"
    ) {
        return Some(Comando::FecharJanela);
    }

    // "abre a lixeira da área de trabalho" também é a lixeira (e não o "Conexão de Área de Trabalho")
    if tem(&n, "lixeira") && !tem_alguma(&n, &["esvaziar", "esvazia", "limpar", "apagar", "apague"])
    {
        return Some(Comando::Pasta("shell:RecycleBinFolder"));
    }

    // Programas e pastas do sistema (só quando a frase é exatamente isso)
    match limpo.as_str() {
        "gerenciador tarefas" | "gerenciador de tarefas" => {
            return Some(Comando::GerenciadorDeTarefas)
        }
        "configuracoes" | "configuracao" => return Some(Comando::Configuracoes),
        "calendario" | "agenda" | "meu calendario" | "minha agenda" => {
            return Some(Comando::Calendario)
        }
        "lixeira" | "cesta de lixo" => return Some(Comando::Pasta("shell:RecycleBinFolder")),
        "este computador" | "meu computador" | "computador" => {
            return Some(Comando::Pasta("shell:MyComputerFolder"))
        }
        "downloads" | "download" | "baixados" | "transferencias" => {
            return Some(Comando::Pasta("shell:Downloads"))
        }
        "documentos" => return Some(Comando::Pasta("shell:Personal")),
        "imagens" | "fotos" | "galeria" | "figuras" => {
            return Some(Comando::Pasta("shell:My Pictures"))
        }
        "musicas" => return Some(Comando::Pasta("shell:My Music")),
        "videos" => return Some(Comando::Pasta("shell:My Video")),
        _ => {}
    }

    // Ditado contínuo: tudo o que você falar é digitado até dizer "parar ditado"
    if matches!(
        limpo.as_str(),
        "iniciar ditado" | "comecar ditado" | "modo ditado" | "ativar ditado" | "inicia ditado"
    ) {
        return Some(Comando::IniciarDitado);
    }
    if matches!(
        limpo.as_str(),
        "parar ditado" | "fim ditado" | "encerrar ditado" | "terminar ditado" | "sair ditado"
    ) {
        return Some(Comando::PararDitado);
    }

    // Mouse: só frases exatas; "clica na lixeira" NÃO clica em nada
    match limpo.as_str() {
        "clicar" | "clica" | "clique" | "clicar aqui" | "clique aqui" => {
            return Some(Comando::Mouse(Mouse::Clicar))
        }
        "clique duplo" | "duplo clique" | "clicar duas vezes" => {
            return Some(Comando::Mouse(Mouse::CliqueDuplo))
        }
        "clique direito" | "botao direito" | "clicar com botao direito" => {
            return Some(Comando::Mouse(Mouse::CliqueDireito))
        }
        "mouse centro" | "mouse no centro" | "mouse para centro" => {
            return Some(Comando::Mouse(Mouse::Centro))
        }
        _ => {}
    }
    {
        // "mouse para cima" / "mouse esquerda muito" -> passos de 80 px (muito = 400 px)
        let p: Vec<&str> = n.split_whitespace().collect();
        if p.first() == Some(&"mouse") {
            let passo = if p.contains(&"muito") || p.contains(&"bastante") {
                400
            } else {
                80
            };
            let dir = p.iter().find_map(|w| match *w {
                "cima" | "acima" | "sobe" | "subir" => Some((0, -passo)),
                "baixo" | "abaixo" | "desce" | "descer" => Some((0, passo)),
                "esquerda" => Some((-passo, 0)),
                "direita" => Some((passo, 0)),
                _ => None,
            });
            if let Some((dx, dy)) = dir {
                return Some(Comando::Mouse(Mouse::Mover(dx, dy)));
            }
        }
    }

    // Teclas
    match limpo.as_str() {
        "copiar" => return Some(Comando::Tecla(Tecla::Copiar)),
        "colar" => return Some(Comando::Tecla(Tecla::Colar)),
        "desfazer" => return Some(Comando::Tecla(Tecla::Desfazer)),
        "salvar" => return Some(Comando::Tecla(Tecla::Salvar)),
        "selecionar tudo" => return Some(Comando::Tecla(Tecla::SelecionarTudo)),
        "fechar aba" => return Some(Comando::Tecla(Tecla::FecharAba)),
        "nova aba" | "abrir nova aba" => return Some(Comando::Tecla(Tecla::NovaAba)),
        "atualizar pagina" | "recarregar pagina" | "atualizar" | "recarregar" => {
            return Some(Comando::Tecla(Tecla::Atualizar))
        }
        _ => {}
    }
    if tem_alguma(
        &n,
        &[
            "aperte enter",
            "aperta enter",
            "pressione enter",
            "da enter",
            "dar enter",
        ],
    ) {
        return Some(Comando::Tecla(Tecla::Enter));
    }
    if tem_alguma(&n, &["rolar", "role", "descer pagina", "descer a pagina"]) || limpo == "descer" {
        return Some(if tem_alguma(&n, &["cima", "subir", "sobe", "acima"]) {
            Comando::Tecla(Tecla::RolarCima)
        } else {
            Comando::Tecla(Tecla::RolarBaixo)
        });
    }
    if tem_alguma(&n, &["subir pagina", "subir a pagina"]) {
        return Some(Comando::Tecla(Tecla::RolarCima));
    }
    None
}

// ---------------------------------------------------------------- execução

/// Monta o script PowerShell que aperta as combinações de teclas (só números).
pub fn script_teclas(combinacoes: &[Vec<u8>]) -> String {
    let mut s = String::from(
        "$d='[DllImport(\"user32.dll\")] public static extern void keybd_event(byte b, byte s, uint f, UIntPtr e);';\
         Add-Type -MemberDefinition $d -Name K -Namespace W;\
         function T($k){ foreach($c in $k){[W.K]::keybd_event($c,0,1,[UIntPtr]::Zero)}; \
         [array]::Reverse($k); foreach($c in $k){[W.K]::keybd_event($c,0,3,[UIntPtr]::Zero)}; \
         Start-Sleep -Milliseconds 8 };",
    );
    for c in combinacoes {
        let lista: Vec<String> = c.iter().map(|v| format!("0x{v:02X}")).collect();
        s.push_str(&format!("T @({});", lista.join(",")));
    }
    s
}

fn powershell(script: &str, texto: Option<&str>) -> Result<(), String> {
    let mut cmd = Proc::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    if let Some(t) = texto {
        cmd.env("JARVIS_TEXTO", t);
    }
    match cmd.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("o PowerShell terminou com erro ({s})")),
        Err(e) => Err(format!("não consegui chamar o PowerShell: {e}")),
    }
}

fn teclas(combinacoes: &[Vec<u8>]) -> Result<(), String> {
    powershell(&script_teclas(combinacoes), None)
}

/// Script do mouse: só números, nada de texto livre.
pub fn script_mouse(m: &Mouse) -> String {
    let base = "Add-Type -AssemblyName System.Windows.Forms; \
        $d='[DllImport(\"user32.dll\")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);'; \
        Add-Type -MemberDefinition $d -Name M -Namespace W; \
        function C($b,$c){ for($i=0;$i -lt $c;$i++){ [W.M]::mouse_event($b,0,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [W.M]::mouse_event($b*2,0,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 60 } };";
    let acao = match m {
        Mouse::Clicar => "C 2 1".to_string(),
        Mouse::CliqueDuplo => "C 2 2".to_string(),
        Mouse::CliqueDireito => "C 8 1".to_string(),
        Mouse::Mover(dx, dy) => format!(
            "$p=[System.Windows.Forms.Cursor]::Position; \
             [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point(($p.X + ({dx})), ($p.Y + ({dy})))"
        ),
        Mouse::Centro => "$b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; \
             [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point(($b.Width/2), ($b.Height/2))"
            .to_string(),
    };
    format!("{base} {acao}")
}

/// URL de busca com TUDO que não é letra/número codificado em %XX.
pub fn url_de_busca(site: Site, termo: &str) -> String {
    let mut q = String::new();
    for b in termo.bytes() {
        if b.is_ascii_alphanumeric() {
            q.push(b as char);
        } else {
            q.push_str(&format!("%{b:02X}"));
        }
    }
    match site {
        Site::Google => format!("https://www.google.com/search?q={q}"),
        Site::YouTube => format!("https://www.youtube.com/results?search_query={q}"),
    }
}

/// Abre um endereço http(s) no navegador PADRÃO pelo método oficial do Windows
/// (o `explorer` com endereço às vezes abre a pasta Documentos).
fn abrir_url(url: &str) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("só abro endereços http(s)".into());
    }
    Proc::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("não consegui abrir o navegador: {e}"))
}

fn abrir_no_explorer(alvo: &str) -> Result<(), String> {
    Proc::new("explorer")
        .arg(alvo)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("não consegui abrir: {e}"))
}

/// Executa o comando. `confirmar` é usada nas ações que reiniciam o PC.
pub fn executar(c: &Comando, confirmar: impl Fn(&str) -> bool) -> Result<(), String> {
    if !cfg!(target_os = "windows") {
        return Err("os comandos de sistema funcionam no Windows".into());
    }
    match c {
        Comando::VolumeMais => teclas(&vec![vec![0xAF]; 5]),
        Comando::VolumeMenos => teclas(&vec![vec![0xAE]; 5]),
        Comando::VolumeNivel(v) => {
            // Cada toque muda 2%: zera (50 toques para baixo) e sobe até o nível.
            let mut seq = vec![vec![0xAE_u8]; 50];
            seq.extend(vec![vec![0xAF_u8]; (*v.min(&100) / 2) as usize]);
            teclas(&seq)
        }
        Comando::Silenciar => teclas(&[vec![0xAD]]),
        Comando::PlayPause => teclas(&[vec![0xB3]]),
        Comando::Proxima => teclas(&[vec![0xB0]]),
        Comando::Anterior => teclas(&[vec![0xB1]]),
        Comando::Bloquear => Proc::new("rundll32.exe")
            .args(["user32.dll,LockWorkStation"])
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string()),
        Comando::Suspender => Proc::new("rundll32.exe")
            .args(["powrprof.dll,SetSuspendState", "0,1,0"])
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string()),
        Comando::Reiniciar => {
            if !confirmar("Tem certeza que quer REINICIAR o computador?") {
                println!("Cancelado.");
                return Ok(());
            }
            println!(
                "Reiniciando em 30s. Para cancelar diga 'cancelar reinício' ou use: shutdown /a"
            );
            Proc::new("shutdown")
                .args(["/r", "/t", "30"])
                .spawn()
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        Comando::CancelarDesligamento => Proc::new("shutdown")
            .arg("/a")
            .status()
            .map(|_| ())
            .map_err(|e| e.to_string()),
        Comando::CapturaDeTela => teclas(&[vec![WIN, 0x2C]]),
        Comando::MostrarDesktop => teclas(&[vec![WIN, 0x44]]),
        Comando::TrocarJanela => teclas(&[vec![ALT, 0x09]]),
        Comando::MaximizarJanela => teclas(&[vec![WIN, 0x26]]),
        Comando::MinimizarJanela => teclas(&[vec![WIN, 0x28]]),
        Comando::FecharJanela => teclas(&[vec![ALT, 0x73]]),
        Comando::GerenciadorDeTarefas => teclas(&[vec![CTRL, SHIFT, 0x1B]]),
        Comando::Configuracoes => abrir_no_explorer("ms-settings:"),
        // painel de notificações e calendário do Windows 11 (Win+N)
        Comando::Calendario => teclas(&[vec![WIN, 0x4E]]),
        Comando::Pasta(p) => abrir_no_explorer(p),
        Comando::Digitar(texto) => powershell(
            "Set-Clipboard -Value $env:JARVIS_TEXTO; Start-Sleep -Milliseconds 150; \
             (New-Object -ComObject WScript.Shell).SendKeys('^v')",
            Some(texto),
        ),
        Comando::Pesquisar { site, termo } => abrir_url(&url_de_busca(*site, termo)),
        Comando::Mouse(m) => powershell(&script_mouse(m), None),
        // o ditado é controlado por quem chama (liga/desliga o modo)
        Comando::IniciarDitado | Comando::PararDitado => Ok(()),
        Comando::Tecla(t) => match t {
            Tecla::Enter => teclas(&[vec![0x0D]]),
            Tecla::Copiar => teclas(&[vec![CTRL, 0x43]]),
            Tecla::Colar => teclas(&[vec![CTRL, 0x56]]),
            Tecla::Desfazer => teclas(&[vec![CTRL, 0x5A]]),
            Tecla::SelecionarTudo => teclas(&[vec![CTRL, 0x41]]),
            Tecla::Salvar => teclas(&[vec![CTRL, 0x53]]),
            Tecla::RolarBaixo => teclas(&[vec![0x22]]),
            Tecla::RolarCima => teclas(&[vec![0x21]]),
            Tecla::FecharAba => teclas(&[vec![CTRL, 0x57]]),
            Tecla::NovaAba => teclas(&[vec![CTRL, 0x54]]),
            Tecla::Atualizar => teclas(&[vec![0x74]]),
        },
    }
}

/// Frase curta para falar depois de executar.
pub fn resposta(c: &Comando) -> Option<String> {
    Some(match c {
        Comando::VolumeNivel(v) => format!("Volume em {v} por cento."),
        Comando::Pesquisar { site, termo } => match site {
            Site::Google => format!("Pesquisando {termo} no Google."),
            Site::YouTube => format!("Procurando {termo} no YouTube."),
        },
        Comando::Reiniciar => return None,
        Comando::CancelarDesligamento => "Cancelado.".into(),
        Comando::Digitar(_) | Comando::Tecla(_) | Comando::Mouse(_) => return None,
        Comando::IniciarDitado => {
            "Ditado ligado. Tudo que você falar será digitado. Diga: parar ditado, para encerrar."
                .into()
        }
        Comando::PararDitado => "Ditado encerrado.".into(),
        _ => "Pronto.".into(),
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn i(f: &str) -> Option<Comando> {
        interpretar(f)
    }

    #[test]
    fn volume() {
        assert_eq!(i("Aumentar o volume"), Some(Comando::VolumeMais));
        assert_eq!(i("abaixa o volume"), Some(Comando::VolumeMenos));
        assert_eq!(i("Volume 50"), Some(Comando::VolumeNivel(50)));
        assert_eq!(
            i("coloca o volume no máximo"),
            Some(Comando::VolumeNivel(100))
        );
        assert_eq!(i("silenciar"), Some(Comando::Silenciar));
        assert_eq!(i("mudo"), Some(Comando::Silenciar));
    }

    #[test]
    fn midia_e_energia() {
        assert_eq!(i("pausar a música"), Some(Comando::PlayPause));
        assert_eq!(i("próxima música"), Some(Comando::Proxima));
        assert_eq!(i("música anterior"), Some(Comando::Anterior));
        assert_eq!(i("bloquear o computador"), Some(Comando::Bloquear));
        assert_eq!(i("reiniciar o computador"), Some(Comando::Reiniciar));
        assert_eq!(
            i("cancelar desligamento"),
            Some(Comando::CancelarDesligamento)
        );
        assert_eq!(i("suspender o computador"), Some(Comando::Suspender));
    }

    #[test]
    fn janelas_e_pastas() {
        assert_eq!(i("Abrir área de trabalho."), Some(Comando::MostrarDesktop));
        assert_eq!(i("minimizar tudo"), Some(Comando::MostrarDesktop));
        assert_eq!(i("trocar de janela"), Some(Comando::TrocarJanela));
        assert_eq!(i("maximizar a janela"), Some(Comando::MaximizarJanela));
        assert_eq!(i("fechar a janela"), Some(Comando::FecharJanela));
        assert_eq!(
            i("Abrir pasta, galeria."),
            Some(Comando::Pasta("shell:My Pictures"))
        );
        assert_eq!(
            i("abrir downloads"),
            Some(Comando::Pasta("shell:Downloads"))
        );
        assert_eq!(i("abrir configurações"), Some(Comando::Configuracoes));
        assert_eq!(i("Abre o Calendário"), Some(Comando::Calendario));
        assert_eq!(i("abrir agenda"), Some(Comando::Calendario));
        assert_eq!(i("tirar print da tela"), Some(Comando::CapturaDeTela));
    }

    #[test]
    fn nao_sequestra_pedidos_de_programas() {
        // têm mais palavras: seguem para o catálogo de programas
        assert_eq!(i("abrir configurações do word"), None);
        assert_eq!(i("abrir documentos do trabalho"), None);
        assert_eq!(i("fechar a janela do telegram"), None);
        assert_eq!(i("abrir o youtube"), None);
        assert_eq!(i("abrir word"), None);
        assert_eq!(i("que horas são"), None);
    }

    #[test]
    fn digitar_preserva_o_texto() {
        assert_eq!(
            i("Digite Olá, tudo bem?"),
            Some(Comando::Digitar("Olá, tudo bem".into()))
        );
        assert_eq!(i("digite"), None);
    }

    #[test]
    fn pesquisar_com_verbo_mal_ouvido() {
        for f in [
            "Pesquisas, Ezequiel Schuster",
            "Pesquisei Ezequiel Schuster",
            "Procura Ezequiel Schuster",
        ] {
            assert_eq!(
                i(f),
                Some(Comando::Pesquisar {
                    site: Site::Google,
                    termo: "ezequiel schuster".into()
                }),
                "{f}"
            );
        }
        // "pesquisa" sozinha ou sem assunto não faz nada
        assert_eq!(i("pesquisas"), None);
    }

    #[test]
    fn pesquisar() {
        assert_eq!(
            i("pesquisar receita de bolo no youtube"),
            Some(Comando::Pesquisar {
                site: Site::YouTube,
                termo: "receita de bolo".into()
            })
        );
        assert_eq!(
            i("Pesquise o dólar hoje."),
            Some(Comando::Pesquisar {
                site: Site::Google,
                termo: "o dolar hoje".into()
            })
        );
    }

    #[test]
    fn mouse_so_com_frases_exatas() {
        assert_eq!(i("clicar"), Some(Comando::Mouse(Mouse::Clicar)));
        assert_eq!(i("Clique duplo."), Some(Comando::Mouse(Mouse::CliqueDuplo)));
        assert_eq!(
            i("clique direito"),
            Some(Comando::Mouse(Mouse::CliqueDireito))
        );
        assert_eq!(
            i("mouse para cima"),
            Some(Comando::Mouse(Mouse::Mover(0, -80)))
        );
        assert_eq!(
            i("mouse para a direita"),
            Some(Comando::Mouse(Mouse::Mover(80, 0)))
        );
        assert_eq!(
            i("mouse para baixo muito"),
            Some(Comando::Mouse(Mouse::Mover(0, 400)))
        );
        assert_eq!(i("mouse no centro"), Some(Comando::Mouse(Mouse::Centro)));
        // frases com mais coisa NUNCA clicam
        assert!(!matches!(i("clica na lixeira"), Some(Comando::Mouse(_))));
        assert!(!matches!(
            i("clicar no botão apagar tudo"),
            Some(Comando::Mouse(_))
        ));
        assert_eq!(i("o mouse está lento"), None);
    }

    #[test]
    fn script_do_mouse_so_tem_numeros() {
        let s = script_mouse(&Mouse::Mover(80, -80));
        assert!(s.contains("($p.X + (80))") && s.contains("($p.Y + (-80))"));
        assert!(script_mouse(&Mouse::Clicar).ends_with("C 2 1"));
    }

    #[test]
    fn ditado() {
        assert_eq!(i("iniciar ditado"), Some(Comando::IniciarDitado));
        assert_eq!(i("Parar ditado."), Some(Comando::PararDitado));
        assert_eq!(i("o ditado do professor"), None);
    }

    #[test]
    fn teclas_e_rolagem() {
        assert_eq!(i("copiar"), Some(Comando::Tecla(Tecla::Copiar)));
        assert_eq!(i("colar"), Some(Comando::Tecla(Tecla::Colar)));
        assert_eq!(
            i("rolar para baixo"),
            Some(Comando::Tecla(Tecla::RolarBaixo))
        );
        assert_eq!(i("rolar para cima"), Some(Comando::Tecla(Tecla::RolarCima)));
        assert_eq!(i("aperte enter"), Some(Comando::Tecla(Tecla::Enter)));
        assert_eq!(i("copiar o arquivo do relatório"), None);
    }

    #[test]
    fn url_nao_deixa_passar_caracteres_perigosos() {
        let u = url_de_busca(Site::Google, "a&b \"c\" | calc");
        assert_eq!(
            u,
            "https://www.google.com/search?q=a%26b%20%22c%22%20%7C%20calc"
        );
        assert!(!u.contains(['&', '"', '|', ' ']));
    }

    #[test]
    fn script_so_tem_numeros_de_tecla() {
        let s = script_teclas(&[vec![0x11, 0x56], vec![0xAF]]);
        assert!(s.contains("T @(0x11,0x56);"));
        assert!(s.contains("T @(0xAF);"));
    }
}

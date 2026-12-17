//! Janela do Jarvis: iniciar/parar a escuta, ver o que ele ouviu, mudar as configurações,
//! instalar Whisper/Piper e apoiar o projeto. Não reconhece voz nem executa comandos sozinha:
//! ela só liga e desliga o `ouvir.exe --sempre` (o mesmo dos arquivos .bat) e mostra o que ele escreve.

#![cfg_attr(windows, windows_subsystem = "windows")]

use eframe::egui::{self, Color32, Margin, Rect, RichText, Stroke};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

const PIX_CHAVE: &str = "daaa8782-8873-4947-8933-a44ccd2612cc";
const PAYPAL_URL: &str = "https://www.paypal.com/qrcodes/p2pqrc/PBJX3EJMY9RBL";
const PAGINA_URL: &str = "https://github.com/te1cnico/jarvis";
const DOWNLOAD_URL: &str = "https://github.com/te1cnico/jarvis/releases/latest";
const SITE_URL: &str = "https://informatica-ezequiel.web.app";
const EMAIL: &str = "te1cnico@gmail.com";
const EMAIL_URL: &str = "mailto:te1cnico@gmail.com";
/// A janela só abre estes endereços (nunca um texto digitado).
const URLS_PERMITIDAS: [&str; 5] = [PAYPAL_URL, PAGINA_URL, DOWNLOAD_URL, SITE_URL, EMAIL_URL];
/// Animação do fundo (o vídeo do rosto, já reduzido para GIF).
const ROSTO_GIF: &[u8] = include_bytes!("../../assets/rosto.gif");
const PROPORCAO_ROSTO: f32 = 16.0 / 9.0;
const MAX_LINHAS: usize = 600;

// ---------- lógica simples (testada) ----------

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Tipo {
    Ouvido,
    Comando,
    Erro,
    Aviso,
    Normal,
}

fn tipo_linha(l: &str) -> Tipo {
    let t = l.trim_start();
    let min = t.to_lowercase();
    if t.starts_with("[ouvi]") {
        Tipo::Ouvido
    } else if t.starts_with("Comando:") {
        Tipo::Comando
    } else if min.starts_with("error") || min.starts_with("erro") || min.contains("não consegui") {
        Tipo::Erro
    } else if t.starts_with("***") || min.starts_with("aviso") {
        Tipo::Aviso
    } else {
        Tipo::Normal
    }
}

fn abrir_permitido(url: &str) -> Result<(), String> {
    if !URLS_PERMITIDAS.contains(&url) {
        return Err("endereço não permitido".into());
    }
    Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("não consegui abrir o navegador: {e}"))
}

fn existe_arquivo(pasta: &Path, nome: &str, prof: usize) -> bool {
    let Ok(itens) = std::fs::read_dir(pasta) else {
        return false;
    };
    for i in itens.flatten() {
        let p = i.path();
        if p.is_file() {
            if p.file_name().and_then(|n| n.to_str()) == Some(nome) {
                return true;
            }
        } else if prof > 0 && p.is_dir() && existe_arquivo(&p, nome, prof - 1) {
            return true;
        }
    }
    false
}

#[derive(Clone)]
struct Campos {
    nome: String,
    tratamento: String,
    ativacao: String,
    voz: String,
    falar: bool,
    conversa: bool,
    internet: bool,
    personalidade: bool,
    verificar_atualizacao: bool,
    animacao: bool,
    busca_chave: String,
}

impl Campos {
    fn de(c: &jarvis::config::Config) -> Campos {
        Campos {
            nome: c.nome.clone(),
            tratamento: c.tratamento.clone(),
            ativacao: c.ativacao.clone(),
            voz: c.voz.clone(),
            falar: c.falar,
            conversa: c.conversa,
            internet: c.internet,
            personalidade: c.personalidade,
            verificar_atualizacao: c.verificar_atualizacao,
            animacao: c.janela_animacao,
            busca_chave: c.busca_chave.clone(),
        }
    }
}

/// Junta os campos da janela ao config.json que já existe, sem apagar o que a janela não mostra
/// (ex.: apelidos de ativação, modelo da IA).
fn mesclar_config(existente: &str, c: &Campos) -> Result<String, String> {
    let mut v: Value = if existente.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(existente).map_err(|e| {
            format!("o config.json atual está com erro ({e}). Corrija antes de salvar")
        })?
    };
    let Some(obj) = v.as_object_mut() else {
        return Err("o config.json atual não é um objeto JSON".into());
    };
    let ativ = c.ativacao.trim();
    if ativ.is_empty() || ativ.chars().count() > 30 {
        return Err("a palavra de ativação deve ter de 1 a 30 letras".into());
    }
    if !["piper", "kokoro", "sistema"].contains(&c.voz.as_str()) {
        return Err("voz inválida".into());
    }
    for (rotulo, t) in [("nome", &c.nome), ("tratamento", &c.tratamento)] {
        if t.chars().count() > 60 || t.chars().any(char::is_control) {
            return Err(format!("o campo {rotulo} está inválido"));
        }
    }
    let chave = c.busca_chave.trim();
    if chave.len() > 200
        || !chave
            .chars()
            .all(|x| x.is_ascii_alphanumeric() || x == '-' || x == '_')
    {
        return Err("a chave de busca só pode ter letras, números, - e _".into());
    }
    obj.insert("nome".into(), json!(c.nome.trim()));
    obj.insert("tratamento".into(), json!(c.tratamento.trim()));
    obj.insert("ativacao".into(), json!(ativ.to_lowercase()));
    obj.insert("voz".into(), json!(c.voz));
    obj.insert("falar".into(), json!(c.falar));
    obj.insert("conversa".into(), json!(c.conversa));
    obj.insert("internet".into(), json!(c.internet));
    obj.insert("personalidade".into(), json!(c.personalidade));
    obj.insert(
        "verificar_atualizacao".into(),
        json!(c.verificar_atualizacao),
    );
    obj.insert("janela_animacao".into(), json!(c.animacao));
    obj.insert("busca_chave".into(), json!(chave));
    serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
}

fn ler_linhas<R: Read + Send + 'static>(origem: R, tx: Sender<String>) {
    std::thread::spawn(move || {
        let mut leitor = BufReader::new(origem);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match leitor.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let l = String::from_utf8_lossy(&buf).trim_end().to_string();
                    if !l.is_empty() && tx.send(l).is_err() {
                        break;
                    }
                }
            }
        }
    });
}

/// Retângulo que cobre toda a área mantendo a proporção do vídeo (corta o que sobra).
fn cobrir(area: Rect, proporcao: f32) -> Rect {
    let (w, h) = (area.width(), area.height());
    let (cw, ch) = if w / h > proporcao {
        (w, w / proporcao)
    } else {
        (h * proporcao, h)
    };
    Rect::from_center_size(area.center(), egui::vec2(cw, ch))
}

// ---------- visual (HUD, no estilo do VideoDesk) ----------

const CIANO: Color32 = Color32::from_rgb(0, 200, 255);
const CIANO_FORTE: Color32 = Color32::from_rgb(0, 226, 255);
const TEXTO: Color32 = Color32::from_rgb(208, 224, 236);
const TEXTO_FRACO: Color32 = Color32::from_rgb(122, 142, 160);
const FUNDO: Color32 = Color32::from_rgb(5, 8, 14);
const VERDE: Color32 = Color32::from_rgb(40, 230, 160);
const ALERTA: Color32 = Color32::from_rgb(255, 190, 60);
const VERMELHO: Color32 = Color32::from_rgb(255, 96, 108);

fn linha(largura: f32, cor: Color32) -> Stroke {
    Stroke::new(largura, cor)
}

fn vidro(alfa: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(9, 16, 28, alfa)
}

fn ciano_a(alfa: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(0, 200, 255, alfa)
}

fn aplicar_estilo(ctx: &egui::Context) {
    // A mesma fonte do VideoDesk (Bahnschrift), se o Windows tiver.
    let mut fontes = egui::FontDefinitions::default();
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\bahnschrift.ttf") {
        fontes
            .font_data
            .insert("bahnschrift".into(), egui::FontData::from_owned(bytes));
        if let Some(f) = fontes.families.get_mut(&egui::FontFamily::Proportional) {
            f.insert(0, "bahnschrift".into());
        }
    }
    ctx.set_fonts(fontes);

    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = vidro(240);
    v.override_text_color = Some(TEXTO);
    v.extreme_bg_color = Color32::from_rgb(4, 8, 14);
    v.selection.bg_fill = ciano_a(70);
    v.selection.stroke = linha(1.0, CIANO_FORTE);
    v.hyperlink_color = CIANO_FORTE;
    v.widgets.noninteractive.bg_stroke = linha(1.0, ciano_a(60));
    let borda = egui::Rounding::same(2.0);
    for (w, alfa_borda, alfa_fundo) in [
        (&mut v.widgets.inactive, 150u8, 16u8),
        (&mut v.widgets.hovered, 255, 40),
        (&mut v.widgets.active, 255, 70),
    ] {
        w.weak_bg_fill = ciano_a(alfa_fundo);
        w.bg_fill = ciano_a(alfa_fundo);
        w.bg_stroke = linha(1.0, ciano_a(alfa_borda));
        w.fg_stroke = linha(1.0, TEXTO);
        w.rounding = borda;
    }
    ctx.set_visuals(v);

    ctx.style_mut(|s| {
        use egui::{FontFamily, FontId, TextStyle};
        s.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(24.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(14.5, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(12.5, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(13.0, FontFamily::Monospace),
            ),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(14.0, 7.0);
    });
}

/// Cantos de "mira" nos quatro cantos, como nos painéis do VideoDesk.
fn cantos(p: &egui::Painter, r: Rect) {
    let t = 14.0;
    let traco = linha(2.0, CIANO);
    for (canto, dx, dy) in [
        (r.left_top(), 1.0, 1.0),
        (r.right_top(), -1.0, 1.0),
        (r.left_bottom(), 1.0, -1.0),
        (r.right_bottom(), -1.0, -1.0),
    ] {
        p.line_segment([canto, canto + egui::vec2(dx * t, 0.0)], traco);
        p.line_segment([canto, canto + egui::vec2(0.0, dy * t)], traco);
    }
}

/// Painel translúcido com borda fina e cantos.
fn painel<R>(ui: &mut egui::Ui, alfa: u8, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let r = egui::Frame::none()
        .fill(vidro(alfa))
        .stroke(linha(1.0, ciano_a(70)))
        .inner_margin(Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        });
    cantos(ui.painter(), r.response.rect);
    r.inner
}

fn titulo(ui: &mut egui::Ui, texto: &str) {
    ui.label(
        RichText::new(texto.to_uppercase())
            .color(CIANO)
            .size(13.0)
            .strong(),
    );
}

fn botao(ui: &mut egui::Ui, texto: &str, cor: Color32) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(texto.to_uppercase()).color(cor).strong())
            .fill(Color32::from_rgba_unmultiplied(
                cor.r(),
                cor.g(),
                cor.b(),
                22,
            ))
            .stroke(linha(1.5, cor))
            .min_size(egui::vec2(150.0, 34.0)),
    )
}

// ---------- a janela ----------

#[derive(PartialEq, Clone, Copy)]
enum Aba {
    Painel,
    Config,
    Instalar,
    Apoiar,
    Contato,
}

struct Janela {
    raiz: PathBuf,
    pasta_exe: PathBuf,
    aba: Aba,
    filho: Option<Child>,
    tx: Sender<String>,
    rx: Receiver<String>,
    linhas: Vec<String>,
    campos: Campos,
    aviso: String,
    versao_nova: Option<String>,
    rx_versao: Receiver<Result<Option<jarvis::atualizacao::Nova>, String>>,
    verificando: bool,
    config_repo: String,
}

impl Janela {
    fn nova() -> Janela {
        let raiz = jarvis::raiz();
        let config = jarvis::config::Config::carregar(&raiz.join("data").join("config.json"));
        let pasta_exe = std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| raiz.clone());
        let (tx, rx) = channel();
        let (tx_v, rx_v) = channel();
        let mut j = Janela {
            raiz,
            pasta_exe,
            aba: Aba::Painel,
            filho: None,
            tx,
            rx,
            linhas: vec!["Pronto. Clique em INICIAR ESCUTA.".into()],
            campos: Campos::de(&config),
            aviso: String::new(),
            versao_nova: None,
            rx_versao: rx_v,
            verificando: false,
            config_repo: config.repositorio.clone(),
        };
        if config.verificar_atualizacao {
            j.verificando = true;
            let repo = config.repositorio;
            std::thread::spawn(move || {
                let _ = tx_v.send(jarvis::atualizacao::verificar(
                    &repo,
                    jarvis::atualizacao::versao_atual(),
                ));
            });
        }
        j
    }

    fn escrever(&mut self, l: impl Into<String>) {
        self.linhas.push(l.into());
        if self.linhas.len() > MAX_LINHAS {
            self.linhas.drain(..self.linhas.len() - MAX_LINHAS);
        }
    }

    fn faltando(&self) -> Vec<&'static str> {
        let mut f = Vec::new();
        if !existe_arquivo(&self.raiz.join("whisper"), "whisper-cli.exe", 3) {
            f.push("Whisper (reconhecimento de voz)");
        }
        if !existe_arquivo(&self.raiz.join("piper"), "piper.exe", 3) {
            f.push("Piper (voz masculina)");
        }
        f
    }

    fn iniciar(&mut self) {
        if self.filho.is_some() {
            return;
        }
        let nome = if cfg!(windows) { "ouvir.exe" } else { "ouvir" };
        let exe = self.pasta_exe.join(nome);
        if !exe.is_file() {
            self.aviso = format!("Não achei o {nome} ao lado desta janela.");
            return;
        }
        let mut cmd = Command::new(&exe);
        cmd.arg("--sempre")
            .current_dir(&self.raiz)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // sem janela preta extra
        }
        match cmd.spawn() {
            Ok(mut c) => {
                if let Some(o) = c.stdout.take() {
                    ler_linhas(o, self.tx.clone());
                }
                if let Some(e) = c.stderr.take() {
                    ler_linhas(e, self.tx.clone());
                }
                self.filho = Some(c);
                self.aviso.clear();
                self.escrever("--- escuta iniciada ---");
            }
            Err(e) => self.aviso = format!("Não consegui iniciar: {e}"),
        }
    }

    fn parar(&mut self) {
        if let Some(mut c) = self.filho.take() {
            let _ = c.kill();
            let _ = c.wait();
            self.escrever("--- escuta parada ---");
        }
    }

    fn salvar_config(&mut self) {
        let caminho = self.raiz.join("data").join("config.json");
        let atual = std::fs::read_to_string(&caminho).unwrap_or_default();
        match mesclar_config(&atual, &self.campos) {
            Ok(novo) => {
                let _ = std::fs::create_dir_all(self.raiz.join("data"));
                if !atual.trim().is_empty() {
                    let _ = std::fs::write(caminho.with_extension("json.bak"), &atual);
                }
                match std::fs::write(&caminho, novo) {
                    Ok(()) => {
                        self.aviso = if self.filho.is_some() {
                            "Salvo. Pare e inicie a escuta de novo para valer.".into()
                        } else {
                            "Salvo.".into()
                        }
                    }
                    Err(e) => self.aviso = format!("Não consegui salvar: {e}"),
                }
            }
            Err(e) => self.aviso = e,
        }
    }

    fn instalar(&mut self) {
        let bat = self.raiz.join("Instalar-Whisper-e-Piper.bat");
        if !bat.is_file() {
            self.aviso = "Não achei o Instalar-Whisper-e-Piper.bat nesta pasta.".into();
            return;
        }
        // caminho fixo, montado por nós; abre numa janela própria para você ver o progresso
        let r = Command::new("cmd")
            .arg("/c")
            .arg("start")
            .arg("")
            .arg(&bat)
            .current_dir(&self.raiz)
            .spawn();
        self.aviso = match r {
            Ok(_) => "Instalador aberto em outra janela. Espere aparecer PRONTO.".into(),
            Err(e) => format!("Não consegui abrir o instalador: {e}"),
        };
    }

    fn botao_link(&mut self, ui: &mut egui::Ui, texto: &str, url: &str) {
        if botao(ui, texto, CIANO).clicked() {
            if let Err(e) = abrir_permitido(url) {
                self.aviso = e;
            }
        }
    }

    // ----- abas -----

    fn aba_painel(&mut self, ui: &mut egui::Ui) {
        let ouvindo = self.filho.is_some();
        ui.horizontal(|ui| {
            let (texto, cor) = if ouvindo {
                ("Parar escuta", VERMELHO)
            } else {
                ("Iniciar escuta", VERDE)
            };
            let b = egui::Button::new(
                RichText::new(texto.to_uppercase())
                    .size(17.0)
                    .strong()
                    .color(cor),
            )
            .fill(Color32::from_rgba_unmultiplied(
                cor.r(),
                cor.g(),
                cor.b(),
                26,
            ))
            .stroke(linha(1.8, cor))
            .min_size(egui::vec2(210.0, 44.0));
            if ui.add(b).clicked() {
                if ouvindo {
                    self.parar();
                } else {
                    self.iniciar();
                }
            }
            if ouvindo {
                ui.label(
                    RichText::new(format!("OUVINDO  ·  diga \"{} ...\"", self.campos.ativacao))
                        .color(VERDE)
                        .strong(),
                );
            } else {
                ui.label(RichText::new("PARADO").color(TEXTO_FRACO).strong());
            }
        });
        let falta = self.faltando();
        if !falta.is_empty() {
            ui.colored_label(
                ALERTA,
                format!("Faltam: {}. Abra a aba INSTALAR.", falta.join(" e ")),
            );
        }
        if let Some(v) = &self.versao_nova {
            ui.colored_label(
                CIANO_FORTE,
                format!("Há uma versão nova do Jarvis: {v}. Veja a aba CONTATO."),
            );
        }
        // deixa o rosto aparecer na parte de cima e põe o registro embaixo
        let alt_log = (ui.available_height() * 0.44).max(140.0);
        ui.add_space((ui.available_height() - alt_log - 40.0).max(0.0));
        titulo(ui, "O que o Jarvis ouviu e fez");
        painel(ui, 185, |ui| {
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .max_height((alt_log - 60.0).max(80.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for l in &self.linhas {
                        let cor = match tipo_linha(l) {
                            Tipo::Ouvido => CIANO_FORTE,
                            Tipo::Comando => VERDE,
                            Tipo::Erro => VERMELHO,
                            Tipo::Aviso => ALERTA,
                            Tipo::Normal => TEXTO,
                        };
                        ui.label(RichText::new(l).monospace().color(cor));
                    }
                });
        });
    }

    fn aba_config(&mut self, ui: &mut egui::Ui) {
        painel(ui, 190, |ui| {
            titulo(ui, "Configurações");
            ui.label(
                RichText::new("As mudanças valem na próxima vez que você iniciar a escuta.")
                    .color(TEXTO_FRACO),
            );
            ui.add_space(4.0);
            egui::Grid::new("config")
                .num_columns(2)
                .spacing([14.0, 10.0])
                .show(ui, |ui| {
                    ui.label("Seu nome");
                    ui.text_edit_singleline(&mut self.campos.nome);
                    ui.end_row();
                    ui.label("Como te chamar (opcional)");
                    ui.text_edit_singleline(&mut self.campos.tratamento);
                    ui.end_row();
                    ui.label("Palavra de ativação");
                    ui.text_edit_singleline(&mut self.campos.ativacao);
                    ui.end_row();
                    ui.label("Voz");
                    egui::ComboBox::from_id_salt("voz")
                        .selected_text(self.campos.voz.clone())
                        .show_ui(ui, |ui| {
                            for v in ["piper", "kokoro", "sistema"] {
                                ui.selectable_value(&mut self.campos.voz, v.to_string(), v);
                            }
                        });
                    ui.end_row();
                    ui.label("Chave de busca (Tavily)");
                    ui.add(egui::TextEdit::singleline(&mut self.campos.busca_chave).password(true));
                    ui.end_row();
                });
            ui.add_space(4.0);
            ui.checkbox(&mut self.campos.falar, "Responder em voz alta");
            ui.checkbox(
                &mut self.campos.personalidade,
                "Respostas com jeito de Jarvis",
            );
            ui.checkbox(
                &mut self.campos.conversa,
                "Conversar com a IA local (Ollama)",
            );
            ui.checkbox(
                &mut self.campos.internet,
                "Permitir pesquisa quando eu pedir \"na internet\"",
            );
            ui.checkbox(
                &mut self.campos.verificar_atualizacao,
                "Avisar quando houver versão nova",
            );
            ui.checkbox(
                &mut self.campos.animacao,
                "Animação do rosto no fundo desta janela",
            );
            ui.add_space(6.0);
            if botao(ui, "Salvar", VERDE).clicked() {
                self.salvar_config();
            }
        });
    }

    fn aba_instalar(&mut self, ui: &mut egui::Ui) {
        let w = existe_arquivo(&self.raiz.join("whisper"), "whisper-cli.exe", 3);
        let m = jarvis::whisper::procurar_modelo(&self.raiz.join("whisper")).is_some();
        let p = existe_arquivo(&self.raiz.join("piper"), "piper.exe", 3);
        painel(ui, 190, |ui| {
            titulo(ui, "Instalação");
            ui.label("O Whisper entende a sua voz e o Piper fala. Os dois são baixados uma vez só, da internet (cerca de 600 MB).");
            ui.add_space(6.0);
            for (ok, nome) in [
                (w, "Whisper (programa)"),
                (m, "Whisper (modelo ggml-small.bin)"),
                (p, "Piper (voz)"),
            ] {
                ui.horizontal(|ui| {
                    if ok {
                        ui.label(RichText::new("INSTALADO").color(VERDE).strong());
                    } else {
                        ui.label(RichText::new("FALTA").color(ALERTA).strong());
                    }
                    ui.label(nome);
                });
            }
            ui.add_space(8.0);
            if botao(ui, "Instalar agora", CIANO).clicked() {
                self.instalar();
            }
            ui.add_space(4.0);
            ui.label(RichText::new("Se o antivírus reclamar, adicione esta pasta às exceções dele (só a pasta, nunca o disco inteiro).").color(TEXTO_FRACO));
        });
    }

    fn aba_apoiar(&mut self, ui: &mut egui::Ui) {
        painel(ui, 195, |ui| {
            titulo(ui, "Apoiar");
            ui.label("Gostou? O Jarvis é gratuito. Se ele te ajudou e você quiser apoiar o criador, é totalmente opcional. A doação não dá direito a suporte nem a funções específicas.");
            ui.add_space(8.0);
            ui.columns(2, |col| {
                col[0].vertical_centered(|ui| {
                    ui.label(RichText::new("PIX").color(CIANO).strong().size(16.0));
                    ui.add(
                        egui::Image::from_bytes(
                            "bytes://pix.jpg",
                            include_bytes!("../../docs/pix-qrcode.jpg").as_slice(),
                        )
                        .max_width(220.0),
                    );
                    ui.label(RichText::new("Chave aleatória").color(TEXTO_FRACO));
                    ui.add(
                        egui::Label::new(RichText::new(PIX_CHAVE).monospace().size(12.0))
                            .selectable(true),
                    );
                    if botao(ui, "Copiar chave Pix", CIANO).clicked() {
                        ui.ctx()
                            .output_mut(|o| o.copied_text = PIX_CHAVE.to_string());
                        self.aviso = "Chave Pix copiada.".into();
                    }
                });
                col[1].vertical_centered(|ui| {
                    ui.label(RichText::new("PAYPAL").color(CIANO).strong().size(16.0));
                    ui.add(
                        egui::Image::from_bytes(
                            "bytes://paypal.png",
                            include_bytes!("../../docs/paypal-qrcode.png").as_slice(),
                        )
                        .max_width(220.0),
                    );
                    ui.label(RichText::new("Ezequiel Schuster").color(TEXTO_FRACO));
                    self.botao_link(ui, "Abrir PayPal", PAYPAL_URL);
                });
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Confira o nome do recebedor (Ezequiel Schuster) no app antes de confirmar.",
                )
                .color(TEXTO_FRACO),
            );
        });
    }

    fn aba_contato(&mut self, ui: &mut egui::Ui) {
        painel(ui, 195, |ui| {
            titulo(ui, "Contato, bugs e sugestões");
            ui.label(
                RichText::new(EMAIL)
                    .monospace()
                    .size(16.0)
                    .color(CIANO_FORTE),
            );
            ui.horizontal(|ui| {
                if botao(ui, "Copiar e-mail", CIANO).clicked() {
                    ui.ctx().output_mut(|o| o.copied_text = EMAIL.to_string());
                    self.aviso = "E-mail copiado.".into();
                }
                self.botao_link(ui, "Escrever e-mail", EMAIL_URL);
                self.botao_link(ui, "Site do criador", SITE_URL);
            });
        });
        ui.add_space(10.0);
        painel(ui, 195, |ui| {
            titulo(ui, "Sobre");
            ui.label(
                RichText::new(format!("JARVIS {}", jarvis::atualizacao::versao_atual()))
                    .size(20.0)
                    .strong(),
            );
            ui.label("Assistente de voz offline em Rust, em português. Criado por Ezequiel Schuster. Código aberto (licença MIT).");
            ui.add_space(4.0);
            if self.verificando {
                ui.label("Procurando versão nova...");
            } else if let Some(v) = &self.versao_nova {
                ui.colored_label(CIANO_FORTE, format!("Versão nova disponível: {v}"));
            } else if !jarvis::atualizacao::repositorio_valido(&self.config_repo) {
                ui.label("Repositório de atualização não configurado.");
            } else {
                ui.label("Você está na versão mais recente (ou sem internet).");
            }
            ui.horizontal(|ui| {
                self.botao_link(ui, "Baixar última versão", DOWNLOAD_URL);
                self.botao_link(ui, "Página do projeto", PAGINA_URL);
            });
            ui.label(RichText::new("Para atualizar: feche o Jarvis, baixe o novo zip, extraia na mesma pasta e escolha Substituir. Suas configurações ficam guardadas.").color(TEXTO_FRACO));
        });
    }

    /// O rosto animado atrás de tudo. Fica mais claro quando o Jarvis está ouvindo.
    fn fundo(&self, ui: &mut egui::Ui) {
        if !self.campos.animacao {
            return;
        }
        let brilho = if self.filho.is_some() { 175 } else { 105 };
        let area = ui.clip_rect();
        egui::Image::from_bytes("bytes://rosto.gif", ROSTO_GIF)
            .tint(Color32::from_gray(brilho))
            .paint_at(ui, cobrir(area, PROPORCAO_ROSTO));
    }
}

impl eframe::App for Janela {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(l) = self.rx.try_recv() {
            self.escrever(l);
        }
        if let Ok(r) = self.rx_versao.try_recv() {
            self.verificando = false;
            if let Ok(Some(nova)) = r {
                self.versao_nova = Some(nova.versao);
            }
        }
        if let Some(c) = &mut self.filho {
            if let Ok(Some(status)) = c.try_wait() {
                self.filho = None;
                self.escrever(format!("--- o Jarvis parou ({status}) ---"));
            }
        }

        let topo = egui::TopBottomPanel::top("topo")
            .frame(
                egui::Frame::none()
                    .fill(vidro(238))
                    .inner_margin(Margin::symmetric(16.0, 9.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("JARVIS")
                            .color(CIANO_FORTE)
                            .size(22.0)
                            .strong(),
                    );
                    ui.add_space(14.0);
                    for (a, nome) in [
                        (Aba::Painel, "PAINEL"),
                        (Aba::Config, "CONFIGURAR"),
                        (Aba::Instalar, "INSTALAR"),
                        (Aba::Apoiar, "APOIAR"),
                        (Aba::Contato, "CONTATO"),
                    ] {
                        let sel = self.aba == a;
                        let r = ui.add(
                            egui::Label::new(
                                RichText::new(nome).size(14.0).strong().color(if sel {
                                    CIANO_FORTE
                                } else {
                                    TEXTO_FRACO
                                }),
                            )
                            .sense(egui::Sense::click()),
                        );
                        if sel {
                            let y = r.rect.bottom() + 4.0;
                            ui.painter().line_segment(
                                [egui::pos2(r.rect.left(), y), egui::pos2(r.rect.right(), y)],
                                linha(2.0, CIANO),
                            );
                        }
                        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            self.aba = a;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (texto, cor) = if self.filho.is_some() {
                            ("OUVINDO", VERDE)
                        } else {
                            ("PARADO", TEXTO_FRACO)
                        };
                        ui.label(RichText::new(texto).color(cor).strong());
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 5.0, cor);
                    });
                });
            });
        let r = topo.response.rect;
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("linha_topo"),
        ))
        .hline(r.x_range(), r.bottom(), linha(1.0, ciano_a(130)));

        if !self.aviso.is_empty() {
            egui::TopBottomPanel::bottom("aviso")
                .frame(
                    egui::Frame::none()
                        .fill(vidro(238))
                        .inner_margin(Margin::symmetric(16.0, 7.0)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.colored_label(ALERTA, &self.aviso);
                        if ui.small_button("x").clicked() {
                            self.aviso.clear();
                        }
                    });
                });
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(FUNDO)
                    .inner_margin(Margin::same(16.0)),
            )
            .show(ctx, |ui| {
                self.fundo(ui);
                match self.aba {
                    Aba::Painel => self.aba_painel(ui),
                    Aba::Config => {
                        egui::ScrollArea::vertical().show(ui, |ui| self.aba_config(ui));
                    }
                    Aba::Instalar => self.aba_instalar(ui),
                    Aba::Apoiar => {
                        egui::ScrollArea::vertical().show(ui, |ui| self.aba_apoiar(ui));
                    }
                    Aba::Contato => self.aba_contato(ui),
                }
            });
        // anima o fundo (e atualiza o registro) sem gastar CPU à toa
        let intervalo = if self.campos.animacao { 70 } else { 250 };
        ctx.request_repaint_after(Duration::from_millis(intervalo));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.parar();
    }
}

fn main() -> eframe::Result<()> {
    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([820.0, 600.0])
            .with_min_inner_size([600.0, 460.0])
            .with_title("Jarvis"),
        ..Default::default()
    };
    eframe::run_native(
        "Jarvis",
        opcoes,
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            aplicar_estilo(&cc.egui_ctx);
            Ok(Box::new(Janela::nova()))
        }),
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    fn campos() -> Campos {
        Campos::de(&jarvis::config::Config::default())
    }

    #[test]
    fn classifica_as_linhas_do_log() {
        assert_eq!(tipo_linha("[ouvi] computador abre o word"), Tipo::Ouvido);
        assert_eq!(tipo_linha("Comando: abre o word"), Tipo::Comando);
        assert_eq!(tipo_linha("Error: algo"), Tipo::Erro);
        assert_eq!(tipo_linha("*** Versão nova do Jarvis"), Tipo::Aviso);
        assert_eq!(tipo_linha("Sempre ouvindo."), Tipo::Normal);
    }

    #[test]
    fn so_abre_enderecos_da_lista() {
        assert!(abrir_permitido("https://evil.example/x").is_err());
        assert!(abrir_permitido("file:///C:/Windows/System32/calc.exe").is_err());
        assert!(
            abrir_permitido("https://www.paypal.com/qrcodes/p2pqrc/PBJX3EJMY9RBL?x=1").is_err()
        );
    }

    #[test]
    fn config_mantem_o_que_a_janela_nao_mostra() {
        let antigo = r#"{"ia_modelo":"qwen2.5:7b","ativacao_extra":["comptador"],"nome":"Velho"}"#;
        let mut c = campos();
        c.nome = "Ezequiel".into();
        c.ativacao = "Computador".into();
        let novo: Value = serde_json::from_str(&mesclar_config(antigo, &c).unwrap()).unwrap();
        assert_eq!(novo["nome"], "Ezequiel");
        assert_eq!(novo["ativacao"], "computador");
        assert_eq!(novo["ia_modelo"], "qwen2.5:7b");
        assert_eq!(novo["ativacao_extra"][0], "comptador");
    }

    #[test]
    fn config_recusa_valores_ruins() {
        let mut c = campos();
        c.ativacao = "   ".into();
        assert!(mesclar_config("", &c).is_err());
        let mut c = campos();
        c.voz = "qualquer".into();
        assert!(mesclar_config("", &c).is_err());
        let mut c = campos();
        c.busca_chave = "tvly-ok\nX-Evil: 1".into();
        assert!(mesclar_config("", &c).is_err());
        let mut c = campos();
        c.nome = "a\u{7}b".into();
        assert!(mesclar_config("", &c).is_err());
        // config.json atual quebrado: não sobrescreve
        assert!(mesclar_config("{ quebrado", &campos()).is_err());
    }

    #[test]
    fn config_gerada_e_lida_pelo_jarvis() {
        let mut c = campos();
        c.nome = "Ana".into();
        c.busca_chave = "tvly-abc_123".into();
        let texto = mesclar_config("", &c).unwrap();
        let lida: jarvis::config::Config = serde_json::from_str(&texto).unwrap();
        assert_eq!(lida.nome, "Ana");
        assert_eq!(lida.busca_chave, "tvly-abc_123");
    }

    #[test]
    fn rosto_cobre_a_area_sem_distorcer() {
        let area = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 500.0));
        let r = cobrir(area, 16.0 / 9.0);
        assert!(r.contains_rect(area));
        assert!((r.width() / r.height() - 16.0 / 9.0).abs() < 0.001);
        assert_eq!(r.center(), area.center());
        // área muito larga: ajusta pela largura
        let larga = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 400.0));
        let r = cobrir(larga, 16.0 / 9.0);
        assert!(r.contains_rect(larga));
    }

    #[test]
    fn acha_arquivo_em_subpasta() {
        let base = std::env::temp_dir().join(format!("jarvis_janela_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("a").join("b")).unwrap();
        std::fs::write(base.join("a").join("b").join("piper.exe"), "x").unwrap();
        assert!(existe_arquivo(&base, "piper.exe", 3));
        assert!(!existe_arquivo(&base, "outro.exe", 3));
        assert!(!existe_arquivo(&base.join("nao_existe"), "piper.exe", 3));
        let _ = std::fs::remove_dir_all(&base);
    }
}

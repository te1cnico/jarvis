//! Conversa no terminal, usada tanto pelo modo texto quanto pelo modo voz.

use crate::apps::{self, Apelidos, Busca, Entrada};
use crate::config::{semente, Config};
use crate::fala::falar;
use crate::processos::{self, Alvo};
use crate::{acoes, normalizar, salvar, sistema, social, tem_negacao, Cerebro, Dataset, Res};
use chrono::Timelike;
use std::io::{self, Write};
use std::path::PathBuf;

pub fn ler(prompt: &str) -> Option<String> {
    print!("{prompt}");
    io::stdout().flush().ok()?;
    let mut linha = String::new();
    match io::stdin().read_line(&mut linha) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(linha.trim().to_string()),
    }
}

/// A confirmação é sempre pelo teclado, para um ruído nunca desligar o PC.
fn confirmar(pergunta: &str) -> bool {
    ler(&format!("{pergunta} (s/n): ")).is_some_and(|r| r.eq_ignore_ascii_case("s"))
}

fn maiuscula(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Primeira execução (ou pasta nova de uma atualização): cria `comandos.json` e `sites.json`
/// a partir dos arquivos `*.padrao.json`. Nunca sobrescreve o que já existe, para as
/// frases que você ensinou e os sites que você acrescentou sobreviverem às atualizações.
pub fn preparar_dados(pasta: &std::path::Path) {
    for (padrao, real) in [
        ("comandos.padrao.json", "comandos.json"),
        ("sites.padrao.json", "sites.json"),
    ] {
        let (origem, destino) = (pasta.join(padrao), pasta.join(real));
        if origem.is_file() && !destino.exists() {
            let _ = std::fs::copy(&origem, &destino);
        }
    }
}

pub struct Assistente {
    pub config: Config,
    pasta: PathBuf,
    dados: Dataset,
    cerebro: Cerebro,
    catalogo: Vec<Entrada>,
    apelidos: Apelidos,
    /// Últimas mensagens da conversa com a IA local: (papel, texto).
    historico: Vec<(String, String)>,
    /// Modo ditado: no "sempre ouvindo", tudo o que você fala é digitado.
    pub ditando: bool,
}

impl Assistente {
    pub fn iniciar() -> Res<Self> {
        let pasta = crate::raiz().join("data");
        preparar_dados(&pasta);
        let mut dados = crate::carregar(&pasta.join("comandos.json"))?;
        // Atualizações: acrescenta comandos novos sem apagar o que você já ensinou.
        if crate::completar_comandos_padrao(&mut dados) {
            let _ = crate::salvar(&pasta.join("comandos.json"), &dados);
        }
        let cerebro = Cerebro::treinar(&dados)?;
        let config = Config::carregar(&pasta.join("config.json"));
        crate::fala::definir_motor(&config.voz);
        let mut catalogo = apps::escanear();
        catalogo.extend(apps::programas(&pasta.join("programas.json")));
        let instalados = catalogo.len();
        catalogo.extend(apps::sites(&pasta.join("sites.json")));
        let apelidos = apps::carregar_apelidos(&pasta.join("apelidos.json"));
        println!(
            "{instalados} programas e {} sites encontrados. Digite 'apps' para listar.",
            catalogo.len() - instalados
        );
        Ok(Assistente {
            config,
            pasta,
            dados,
            cerebro,
            catalogo,
            apelidos,
            historico: Vec::new(),
            ditando: false,
        })
    }

    /// Ao abrir: avisa (na tela e em voz) se há versão nova no GitHub. Falhas ficam em silêncio.
    pub fn avisar_atualizacao(&self) {
        if !self.config.verificar_atualizacao {
            return;
        }
        let atual = crate::atualizacao::versao_atual();
        if let Ok(Some(nova)) = crate::atualizacao::verificar(&self.config.repositorio, atual) {
            println!(
                "\n*** Versão nova do Jarvis: {} (a sua é {atual}). Baixe em: {}\n",
                nova.versao, nova.pagina
            );
            crate::fala::falar(
                &self
                    .config
                    .chamando("há uma versão nova do Jarvis. O endereço para baixar está na tela."),
                self.config.falar,
            );
        }
    }

    /// Nomes que o reconhecimento de voz deve esperar ouvir (ajuda com "youtube", "steam"...).
    pub fn dica_de_voz(&self) -> String {
        let mut dica = format!("{}. ", maiuscula(&self.config.ativacao));
        let mut nomes: Vec<String> = Vec::new();
        let mut somar = |nome: &str| {
            let nome = nome.trim();
            if !nome.is_empty() && !nomes.iter().any(|n| n.eq_ignore_ascii_case(nome)) {
                nomes.push(nome.to_string());
            }
        };
        // 1) palavras que você mesmo quer que ela conheça: data/dica.txt (uma por linha ou separadas por vírgula)
        if let Ok(txt) = std::fs::read_to_string(self.pasta.join("dica.txt")) {
            txt.split(['\n', ',']).for_each(&mut somar);
        }
        // 2) o que você mais abre (data/usados.txt, o mais frequente primeiro)
        let mut contagem: Vec<(String, usize)> = Vec::new();
        if let Ok(txt) = std::fs::read_to_string(self.pasta.join("usados.txt")) {
            for linha in txt.lines().map(str::trim).filter(|l| !l.is_empty()) {
                match contagem.iter_mut().find(|(n, _)| n == linha) {
                    Some((_, c)) => *c += 1,
                    None => contagem.push((linha.to_string(), 1)),
                }
            }
        }
        contagem.sort_by_key(|b| std::cmp::Reverse(b.1));
        contagem.iter().for_each(|(n, _)| somar(n));
        // 3) programas com apelido que você ensinou
        self.apelidos.values().for_each(|n| somar(n));
        // 4) sites e, por fim, o resto dos programas
        let sites = self
            .catalogo
            .iter()
            .rev()
            .take_while(|e| e.alvo.starts_with("http"));
        let apps = self.catalogo.iter().filter(|e| !e.alvo.starts_with("http"));
        sites.chain(apps).for_each(|e| somar(&e.nome));

        for n in nomes {
            if dica.len() + n.len() > 380 {
                break;
            }
            dica.push_str(&n);
            dica.push_str(", ");
        }
        dica.trim_end_matches(", ").to_string()
    }

    /// Anota que um programa foi aberto (alimenta a dica de voz).
    fn anotar_uso(&self, nome: &str) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.pasta.join("usados.txt"))
        {
            let _ = writeln!(f, "{nome}");
        }
    }

    pub fn listar(&self) {
        let mut nomes: Vec<&str> = self.catalogo.iter().map(|e| e.nome.as_str()).collect();
        nomes.sort_by_key(|n| normalizar(n));
        for n in nomes {
            println!("  {n}");
        }
    }

    fn dizer(&self, texto: &str) {
        falar(texto, self.config.falar);
    }

    /// Modo ditado: digita o que foi ouvido, a não ser que seja "parar ditado".
    /// Devolve true se tratou a frase (então ela não passa pelo resto).
    pub fn ditar(&mut self, texto: &str) -> bool {
        if !self.ditando {
            return false;
        }
        if matches!(
            sistema::interpretar(texto),
            Some(sistema::Comando::PararDitado)
        ) {
            self.ditando = false;
            self.dizer("Ditado encerrado.");
            return true;
        }
        let digitado = format!("{} ", texto.trim());
        println!("[ditado] {digitado}");
        if let Err(e) = sistema::executar(&sistema::Comando::Digitar(digitado), confirmar) {
            println!("Não consegui digitar: {e}");
        }
        true
    }

    pub fn tratar(&mut self, frase: &str, pode_ensinar: bool) -> Res<()> {
        let hora = chrono::Local::now().hour();
        let pergunta = self.config.pergunta(semente());
        if let Some(resposta) = social::responder(frase, self.config.chamar(), hora, &pergunta) {
            self.dizer(&resposta);
            return Ok(());
        }

        if !tem_negacao(frase) && self.config.internet {
            if let Some(termo) = crate::ia::pedido_online(frase) {
                if termo.is_empty() {
                    self.dizer(
                        "Pesquisar o quê? Diga, por exemplo: pesquise na internet Santos Dumont.",
                    );
                } else {
                    self.consultar_online(&termo, frase);
                }
                return Ok(());
            }
        }

        if !tem_negacao(frase) {
            if let Some(comando) = sistema::interpretar(frase) {
                println!("[sistema: {comando:?}]");
                match comando {
                    sistema::Comando::IniciarDitado => self.ditando = true,
                    sistema::Comando::PararDitado => self.ditando = false,
                    _ => {}
                }
                match sistema::executar(&comando, confirmar) {
                    Ok(()) => {
                        if let Some(r) = sistema::resposta(&comando) {
                            let r = if r == "Pronto." {
                                self.config.pronto(semente())
                            } else {
                                self.config.chamando(&r)
                            };
                            self.dizer(&r);
                        }
                    }
                    Err(e) => self.dizer(&format!("Não consegui: {e}")),
                }
                return Ok(());
            }
            if let Some(alvo) = apps::extrair_fechar(frase) {
                self.fechar(&alvo);
                return Ok(());
            }
        }

        let pedido = apps::extrair_alvo(frase).filter(|_| !tem_negacao(frase));
        if let Some(alvo) = &pedido {
            match apps::buscar(alvo, &self.catalogo, &self.apelidos) {
                Busca::Achou(e) => {
                    self.dizer(&self.config.abrindo(&e.nome, semente()));
                    match apps::abrir(e) {
                        Ok(()) => self.anotar_uso(&e.nome),
                        Err(erro) => self.dizer(&format!("Não consegui abrir: {erro}")),
                    }
                    return Ok(());
                }
                Busca::Duvida(v) => {
                    let nomes: Vec<&str> = v.iter().map(|e| e.nome.as_str()).collect();
                    self.dizer(&format!(
                        "Encontrei mais de um: {}. Qual deles?",
                        nomes.join(", ")
                    ));
                    return Ok(());
                }
                Busca::Parecido(e) => {
                    let e = e.clone();
                    if pode_ensinar && self.confirmar_parecido(alvo, &e) {
                        return Ok(());
                    }
                    if !pode_ensinar {
                        self.dizer(&format!(
                            "Não tenho certeza se você quis dizer {}, então não abri.",
                            e.nome
                        ));
                        return Ok(());
                    }
                }
                Busca::Nada => {}
            }
        }

        let p = self.cerebro.classificar(frase);
        println!(
            "[palpite: {} | confiança: {:.1}%]",
            p.intencao,
            p.confianca * 100.0
        );
        match p.aceito() {
            Some("ver_hora") => {
                let agora = chrono::Local::now();
                let fala = social::hora_falada(agora.hour(), agora.minute());
                self.dizer(&self.config.chamando(&fala));
            }
            Some("ver_data") => {
                use chrono::Datelike;
                let h = chrono::Local::now();
                let fala = social::data_falada(
                    h.weekday().num_days_from_monday(),
                    h.day(),
                    h.month(),
                    h.year() as u32,
                );
                self.dizer(&self.config.chamando(&fala));
            }
            Some(intencao) => acoes::executar(intencao, confirmar, self.config.falar),
            None if p.negada => self.dizer("Entendi que é uma negação, então não vou fazer nada."),
            None => {
                if pedido.is_none() && self.conversar(frase) {
                    return Ok(());
                }
                self.dizer("Não tenho certeza, então não vou executar nada.");
                self.anotar(frase);
                if !pode_ensinar {
                    return Ok(());
                }
                if let Some(alvo) = &pedido {
                    if self.ensinar_apelido(alvo)? {
                        return Ok(());
                    }
                } else if self.sugerir(frase) {
                    return Ok(());
                }
                if self.ensinar(frase) {
                    salvar(&self.pasta.join("comandos.json"), &self.dados)?;
                    self.cerebro = Cerebro::treinar(&self.dados)?;
                    println!("Aprendido! Modelo treinado de novo.");
                }
            }
        }
        Ok(())
    }

    /// Guarda o que ela ouviu e não entendeu, para você ver depois em data/nao_entendi.txt
    fn anotar(&self, frase: &str) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.pasta.join("nao_entendi.txt"))
        {
            let _ = writeln!(f, "{}", frase.trim());
        }
    }

    fn fechar(&self, alvo: &str) {
        let procs = match processos::listar() {
            Ok(p) => p,
            Err(e) => return self.dizer(&format!("Não consegui ver os programas abertos: {e}")),
        };
        match processos::escolher(alvo, &procs) {
            Alvo::Nenhum => self.dizer(&format!("Não achei \"{alvo}\" aberto.")),
            Alvo::Varios(v) => {
                let nomes: Vec<String> = v.iter().map(|i| processos::nome_amigavel(i)).collect();
                self.dizer(&format!(
                    "Achei mais de um aberto: {}. Qual deles?",
                    nomes.join(", ")
                ));
            }
            Alvo::Um(imagem) => {
                let nome = processos::nome_amigavel(&imagem);
                self.dizer(&self.config.fechando(&nome, semente()));
                match processos::fechar(&imagem, confirmar) {
                    Ok(true) => self.dizer(&self.config.pronto(semente())),
                    Ok(false) => self.dizer("Não fechei."),
                    Err(e) => self.dizer(&format!("Não consegui fechar: {e}")),
                }
            }
        }
    }

    /// Você pediu "na internet": busca na Wikipédia e FALA um resumo.
    /// Só o termo da busca sai do PC, e só quando você pede.
    fn consultar_online(&mut self, termo: &str, frase: &str) {
        // 1) busca na internet inteira (Tavily), se você pôs a chave; 2) Wikipédia
        if !self.config.busca_chave.trim().is_empty() {
            println!("[buscando na internet: {termo}]");
            match crate::ia::tavily(self.config.busca_chave.trim(), termo) {
                Ok((resposta, trechos)) => {
                    if let Some(fala) =
                        self.resumir(frase, "a busca na internet", &trechos, resposta)
                    {
                        self.dizer(&format!("Segundo a busca na internet, {fala}"));
                        return;
                    }
                }
                Err(e) => println!("[busca na internet falhou: {e}] usando a Wikipédia"),
            }
        }
        println!("[consultando a Wikipédia: {termo}]");
        let (titulo, texto) = match crate::ia::wikipedia(termo) {
            Ok(v) => v,
            Err(e) => {
                // "sem conexão..." = problema de rede; senão a Wikipédia respondeu e não tem o assunto
                let fala = if e.starts_with("sem conexão") {
                    format!("Não consegui consultar a internet. {e}")
                } else {
                    format!("{e}. Tente falar o nome de novo, ou diga: pesquise {termo}, para abrir no Google.")
                };
                self.dizer(&fala);
                return;
            }
        };
        let fonte = format!("a Wikipédia sobre \"{titulo}\"");
        if let Some(fala) = self.resumir(frase, &fonte, &texto, None) {
            self.dizer(&format!("Segundo a Wikipédia, {fala}"));
        }
    }

    /// Resume o texto da fonte em até 2 frases (IA local), ou usa a resposta pronta, ou lê o começo.
    fn resumir(
        &self,
        frase: &str,
        fonte: &str,
        texto: &str,
        pronta: Option<String>,
    ) -> Option<String> {
        if let Some(r) = pronta {
            return Some(crate::ia::limpar_resposta(&r, crate::ia::MAX_CARACTERES));
        }
        if texto.trim().is_empty() {
            return None;
        }
        let resumo = if self.config.conversa {
            let sistema = "Responda em português do Brasil, em NO MÁXIMO duas frases curtas, \
                           sem listas nem símbolos, usando SOMENTE o texto fornecido. Se o \
                           texto não responder, diga que não achou a resposta.";
            let pedido = format!("Texto de {fonte}:\n{texto}\n\nPergunta: {frase}");
            crate::ia::perguntar(
                &self.config.ia_endereco,
                &self.config.ia_modelo,
                sistema,
                &[],
                &pedido,
            )
            .ok()
            .filter(|r| !r.is_empty())
        } else {
            None
        };
        Some(resumo.unwrap_or_else(|| crate::ia::limpar_resposta(texto, 300)))
    }

    /// Não era comando: pergunta à IA local (Ollama) e FALA a resposta.
    /// A resposta nunca é executada. Devolve false se não houve conversa.
    fn conversar(&mut self, frase: &str) -> bool {
        use chrono::Datelike;
        if !self.config.conversa || frase.split_whitespace().count() < 3 {
            return false;
        }
        let h = chrono::Local::now();
        let agora = format!(
            "{} {}",
            social::data_falada(
                h.weekday().num_days_from_monday(),
                h.day(),
                h.month(),
                h.year() as u32
            ),
            social::hora_falada(h.hour(), h.minute())
        );
        let sistema = crate::ia::prompt_sistema(&self.config.nome, self.config.chamar(), &agora);
        println!("[IA local pensando...]");
        match crate::ia::perguntar(
            &self.config.ia_endereco,
            &self.config.ia_modelo,
            &sistema,
            &self.historico,
            frase,
        ) {
            Ok(r) if !r.is_empty() => {
                self.historico.push(("user".into(), frase.to_string()));
                self.historico.push(("assistant".into(), r.clone()));
                let excesso = self.historico.len().saturating_sub(crate::ia::MEMORIA);
                self.historico.drain(..excesso);
                self.dizer(&r);
                true
            }
            Ok(_) => false,
            Err(e) => {
                println!("[IA local indisponível: {e}]");
                false
            }
        }
    }

    /// "river" parece "Driver Booster", mas pode não ser: pergunta antes de abrir.
    /// Se você disser que sim, guarda como apelido e da próxima vez abre direto.
    fn confirmar_parecido(&mut self, alvo: &str, e: &Entrada) -> bool {
        println!("Ouvi \"{alvo}\". Você quis abrir {}?", e.nome);
        let r = ler("[s] sim  [Enter] não: ").unwrap_or_default();
        if !matches!(r.to_lowercase().as_str(), "s" | "sim") {
            return false;
        }
        self.apelidos.insert(normalizar(alvo), e.nome.clone());
        let _ = apps::salvar_apelidos(&self.pasta.join("apelidos.json"), &self.apelidos);
        self.dizer(&self.config.abrindo(&e.nome, semente()));
        match apps::abrir(e) {
            Ok(()) => self.anotar_uso(&e.nome),
            Err(erro) => self.dizer(&format!("Não consegui abrir: {erro}")),
        }
        true
    }

    /// A frase não tinha verbo reconhecível ("FlashPowerOne"), mas tem o nome de um programa.
    /// Só sugere e pergunta; nada é feito sem você apertar uma tecla.
    fn sugerir(&self, frase: &str) -> bool {
        let Some(e) = apps::sugestao(frase, &self.catalogo) else {
            return false;
        };
        println!("Entendi o nome \"{}\", mas não o que fazer.", e.nome);
        let r = ler("[a] abrir  [f] fechar  [Enter] nada: ").unwrap_or_default();
        match r.to_lowercase().as_str() {
            "a" => {
                self.dizer(&self.config.abrindo(&e.nome, semente()));
                match apps::abrir(e) {
                    Ok(()) => self.anotar_uso(&e.nome),
                    Err(erro) => self.dizer(&format!("Não consegui abrir: {erro}")),
                }
                true
            }
            "f" => {
                self.fechar(&e.nome);
                true
            }
            _ => false,
        }
    }

    /// "abre o estima" -> o usuário aponta que é o Steam. Vale para sempre.
    fn ensinar_apelido(&mut self, alvo: &str) -> Res<bool> {
        let opcoes: Vec<Entrada> = apps::parecidos(alvo, &self.catalogo, 8)
            .into_iter()
            .cloned()
            .collect();
        println!("Não achei \"{alvo}\". Você quis abrir algum destes? (Enter = nenhum)");
        for (i, e) in opcoes.iter().enumerate() {
            println!("  {}. {}", i + 1, e.nome);
        }
        let escolha = ler("Número: ").and_then(|r| r.parse::<usize>().ok());
        let Some(e) = escolha
            .and_then(|n| n.checked_sub(1))
            .and_then(|i| opcoes.get(i))
        else {
            return Ok(false);
        };
        self.apelidos.insert(normalizar(alvo), e.nome.clone());
        apps::salvar_apelidos(&self.pasta.join("apelidos.json"), &self.apelidos)?;
        println!("Anotado: \"{alvo}\" = {}. Abrindo...", e.nome);
        if let Err(erro) = apps::abrir(e) {
            println!("Não consegui abrir: {erro}");
        }
        Ok(true)
    }

    /// Pergunta o que a frase significava. Devolve true se aprendeu.
    fn ensinar(&mut self, frase: &str) -> bool {
        let nomes: Vec<String> = self.dados.keys().cloned().collect();
        println!("Era algum destes comandos? (Enter = não ensinar)");
        for (i, nome) in nomes.iter().enumerate() {
            println!("  {}. {nome}", i + 1);
        }
        let escolha = ler("Número: ").and_then(|r| r.parse::<usize>().ok());
        let Some(nome) = escolha
            .and_then(|n| n.checked_sub(1))
            .and_then(|i| nomes.get(i))
        else {
            return false;
        };
        let frases = self.dados.entry(nome.clone()).or_default();
        let nova = normalizar(frase);
        if frases.iter().any(|f| normalizar(f) == nova) {
            println!("Essa frase já está nessa intenção.");
            return false;
        }
        frases.push(frase.to_string());
        true
    }
}

#[cfg(test)]
mod testes_dados {
    use super::preparar_dados;
    use std::fs;

    #[test]
    fn cria_do_padrao_e_nunca_sobrescreve() {
        let pasta = std::env::temp_dir().join(format!("jarvis_dados_{}", std::process::id()));
        let _ = fs::remove_dir_all(&pasta);
        fs::create_dir_all(&pasta).unwrap();
        fs::write(pasta.join("comandos.padrao.json"), "PADRAO").unwrap();
        fs::write(pasta.join("sites.padrao.json"), "PADRAO").unwrap();
        // você já tinha um sites.json com coisa sua
        fs::write(pasta.join("sites.json"), "MEU").unwrap();

        preparar_dados(&pasta);

        assert_eq!(
            fs::read_to_string(pasta.join("comandos.json")).unwrap(),
            "PADRAO"
        );
        assert_eq!(fs::read_to_string(pasta.join("sites.json")).unwrap(), "MEU");
        // segunda vez: continua igual
        fs::write(pasta.join("comandos.json"), "ENSINADO").unwrap();
        preparar_dados(&pasta);
        assert_eq!(
            fs::read_to_string(pasta.join("comandos.json")).unwrap(),
            "ENSINADO"
        );
        let _ = fs::remove_dir_all(&pasta);
    }
}

//! Configurações simples em data/config.json (todas opcionais).

use serde::Deserialize;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, path::Path};

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Seu nome.
    pub nome: String,
    /// Como ela te chama, se não for pelo nome (ex.: "senhor", "chefe").
    pub tratamento: String,
    /// Palavra dita antes do comando no modo "sempre ouvindo" (ex.: "jarvis").
    pub ativacao: String,
    /// Outras grafias que o reconhecimento pode escrever (ex.: "jarves").
    pub ativacao_extra: Vec<String>,
    /// Responder em voz alta.
    pub falar: bool,
    /// Voz: "piper" (padrão), "kokoro" ou "sistema".
    pub voz: String,
    /// Conversar com a IA local (Ollama) quando a frase não é um comando.
    pub conversa: bool,
    /// Permite consultas na internet (Wikipédia) SÓ quando você pede "na internet"/"online".
    pub internet: bool,
    /// Chave gratuita do Tavily (tavily.com) para buscar na internet inteira. Vazio = só Wikipédia.
    pub busca_chave: String,
    /// Avisar quando houver versão nova no GitHub (só lê o número da versão).
    pub verificar_atualizacao: bool,
    /// Repositório do projeto no GitHub, "dono/nome".
    pub repositorio: String,
    /// Animação (rosto) no fundo da janela do Jarvis.
    pub janela_animacao: bool,
    /// Arquivo de fundo da janela (GIF, PNG ou JPG). Vazio: o rosto que vem no programa.
    pub janela_fundo: String,
    /// Mostrar, na janela, a divulgação dos outros apps do criador.
    pub janela_anuncios: bool,
    /// Modelo do Ollama (ex.: "qwen2.5:3b").
    pub ia_modelo: String,
    /// Endereço do Ollama. Só aceita o próprio PC.
    pub ia_endereco: String,
    /// Respostas com jeito de Jarvis ("Às suas ordens, senhor...").
    pub personalidade: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            nome: "amigo".into(),
            tratamento: String::new(),
            ativacao: "computador".into(),
            ativacao_extra: Vec::new(),
            falar: true,
            voz: "piper".into(),
            personalidade: true,
            conversa: true,
            internet: true,
            busca_chave: String::new(),
            verificar_atualizacao: true,
            repositorio: crate::atualizacao::REPOSITORIO_PADRAO.into(),
            janela_animacao: true,
            janela_fundo: String::new(),
            janela_anuncios: true,
            ia_modelo: "qwen2.5:3b".into(),
            ia_endereco: "http://127.0.0.1:11434".into(),
        }
    }
}

/// Número que muda a cada chamada, para variar as frases.
pub fn semente() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64 / 1000)
        .unwrap_or(0)
}

impl Config {
    /// Arquivo ausente ou inválido: usa os padrões e avisa.
    pub fn carregar(caminho: &Path) -> Config {
        match fs::read_to_string(caminho) {
            Err(_) => Config::default(),
            Ok(t) => serde_json::from_str(&t).unwrap_or_else(|e| {
                println!(
                    "Aviso: {} inválido ({e}). Usando padrões.",
                    caminho.display()
                );
                Config::default()
            }),
        }
    }

    /// Como ela te chama nas frases.
    pub fn chamar(&self) -> &str {
        if self.tratamento.trim().is_empty() {
            &self.nome
        } else {
            &self.tratamento
        }
    }

    /// A palavra de ativação e suas grafias alternativas.
    pub fn ativacoes(&self) -> Vec<String> {
        let mut v = vec![self.ativacao.clone()];
        v.extend(self.ativacao_extra.iter().cloned());
        v
    }

    /// Com a personalidade ligada, começa a frase chamando você: "Ezequiel, agora são...".
    pub fn chamando(&self, frase: &str) -> String {
        if !self.personalidade {
            return frase.to_string();
        }
        let mut letras = frase.chars();
        let resto = match letras.next() {
            Some(p) => p.to_lowercase().collect::<String>() + letras.as_str(),
            None => String::new(),
        };
        format!("{}, {resto}", self.chamar())
    }

    fn variar(&self, opcoes: &[String], semente: u64) -> String {
        if !self.personalidade {
            return opcoes[0].clone();
        }
        opcoes[semente as usize % opcoes.len()].clone()
    }

    pub fn abrindo(&self, alvo: &str, semente: u64) -> String {
        let c = self.chamar();
        self.variar(
            &[
                format!("Abrindo {alvo}."),
                format!("Às suas ordens, {c}. Abrindo {alvo}."),
                format!("Imediatamente, {c}. Abrindo {alvo}."),
                format!("Claro, {c}. Abrindo {alvo}."),
                format!("{c}, abrindo {alvo}."),
            ],
            semente,
        )
    }

    pub fn fechando(&self, alvo: &str, semente: u64) -> String {
        let c = self.chamar();
        self.variar(
            &[
                format!("Fechando {alvo}."),
                format!("Encerrando {alvo}, {c}."),
                format!("Como quiser, {c}. Fechando {alvo}."),
                format!("{c}, fechando {alvo}."),
            ],
            semente,
        )
    }

    pub fn pronto(&self, semente: u64) -> String {
        let c = self.chamar();
        self.variar(
            &[
                "Pronto.".into(),
                format!("Feito, {c}."),
                format!("Pronto, {c}."),
                format!("Concluído, {c}."),
            ],
            semente,
        )
    }

    /// Fecho do cumprimento: "O que vamos fazer hoje?"
    pub fn pergunta(&self, semente: u64) -> String {
        self.variar(
            &[
                "O que vamos fazer hoje?".into(),
                "Em que posso ajudar?".into(),
                "Pronto para começar.".into(),
            ],
            semente,
        )
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn chama_pelo_tratamento_ou_pelo_nome() {
        let mut c = Config::default();
        assert_eq!(c.chamar(), "amigo");
        c.tratamento = "senhor".into();
        assert_eq!(c.chamar(), "senhor");
    }

    #[test]
    fn sem_personalidade_so_frase_simples() {
        let c = Config {
            personalidade: false,
            ..Config::default()
        };
        for s in 0..10 {
            assert_eq!(c.abrindo("Steam", s), "Abrindo Steam.");
            assert_eq!(c.pronto(s), "Pronto.");
        }
    }

    #[test]
    fn com_personalidade_varia_e_cita_o_alvo() {
        let c = Config {
            tratamento: "senhor".into(),
            ..Config::default()
        };
        let frases: std::collections::HashSet<String> =
            (0..4).map(|s| c.abrindo("Steam", s)).collect();
        assert_eq!(frases.len(), 4);
        assert!(frases.iter().all(|f| f.contains("Steam")));
        assert!(frases.contains("Às suas ordens, senhor. Abrindo Steam."));
    }

    #[test]
    fn config_antiga_continua_valida() {
        let c: Config =
            serde_json::from_str(r#"{"nome":"Ezequiel","ativacao":"computador","falar":true}"#)
                .unwrap();
        assert!(c.personalidade);
        assert_eq!(c.ativacoes(), vec!["computador"]);
    }

    #[test]
    fn ativacoes_incluem_as_alternativas() {
        let c: Config =
            serde_json::from_str(r#"{"ativacao":"jarvis","ativacao_extra":["jarves","garvis"]}"#)
                .unwrap();
        assert_eq!(c.ativacoes(), vec!["jarvis", "jarves", "garvis"]);
    }

    #[test]
    fn chama_pelo_nome() {
        let mut c = Config::default();
        assert_eq!(
            c.chamando("Agora são dez horas."),
            "amigo, agora são dez horas."
        );
        c.tratamento = "chefe".into();
        assert_eq!(c.chamando("Pronto."), "chefe, pronto.");
        c.personalidade = false;
        assert_eq!(c.chamando("Pronto."), "Pronto.");
    }

    #[test]
    fn nome_aparece_em_quase_todas_as_frases() {
        let c = Config::default();
        let com_nome = (0..5)
            .filter(|i| c.abrindo("X", *i).contains("amigo"))
            .count();
        assert!(com_nome >= 4);
    }
}

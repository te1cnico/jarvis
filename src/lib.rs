//! Cérebro da IA: TF-IDF + Regressão Logística Multinomial (linfa), 100% offline.

pub mod acoes;
pub mod apps;
pub mod atualizacao;
pub mod audio;
pub mod config;
pub mod fala;
pub mod ia;
pub mod processos;
pub mod sistema;
pub mod social;
pub mod terminal;
pub mod whisper;

use linfa::prelude::*;
use linfa_logistic::{MultiFittedLogisticRegression, MultiLogisticRegression};
use ndarray::{Array1, Array2};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::error::Error;
use std::fs;
use std::path::Path;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// Confiança mínima para aceitar um comando.
pub const LIMIAR: f64 = 0.80;
/// Classe das frases que NÃO são comandos.
pub const DESCONHECIDO: &str = "desconhecido";
/// Regularização: quanto menor, mais "confiante" o modelo fica.
const ALPHA: f64 = 0.01;
/// Fração mínima de palavras já vistas no treino.
const COBERTURA_MINIMA: f64 = 0.5;
/// Palavras que invertem o pedido. Uma frase com elas nunca é executada.
const NEGACOES: [&str; 4] = ["nao", "nunca", "nem", "jamais"];
/// Palavras de enchimento, ignoradas no cálculo de cobertura.
const ENCHIMENTO: [&str; 14] = [
    "a", "o", "as", "os", "um", "uma", "me", "mim", "pra", "para", "por", "favor", "ai", "ia",
];

/// intenção -> lista de frases de exemplo
pub type Dataset = BTreeMap<String, Vec<String>>;
pub type Res<T> = Result<T, Box<dyn Error>>;

pub fn carregar(caminho: &Path) -> Res<Dataset> {
    let texto = fs::read_to_string(caminho)
        .map_err(|e| format!("não consegui ler {}: {e}", caminho.display()))?;
    Ok(serde_json::from_str(&texto)?)
}

/// Frases de comandos adicionados em versões novas.
const FRASES_DATA: [&str; 15] = [
    "que dia e hoje",
    "qual a data de hoje",
    "que dia da semana e hoje",
    "qual e a data",
    "me diz a data",
    "que data e hoje",
    "hoje e que dia",
    "em que dia estamos",
    "data de hoje",
    "que dia do mes e hoje",
    "dia de hoje",
    "hoje e que dia da semana",
    "me fala a data de hoje",
    "sabe que dia e hoje",
    "qual o dia de hoje",
];

/// Garante que o comando `ver_data` exista no dataset. Devolve true se mudou algo.
pub fn completar_comandos_padrao(dados: &mut Dataset) -> bool {
    if dados.contains_key("ver_data") {
        return false;
    }
    dados.insert(
        "ver_data".to_string(),
        FRASES_DATA.iter().map(|f| f.to_string()).collect(),
    );
    true
}

/// Grava em arquivo temporário e depois renomeia, para nunca corromper o dataset.
pub fn salvar(caminho: &Path, dados: &Dataset) -> Res<()> {
    let tmp = caminho.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(dados)?)?;
    fs::rename(&tmp, caminho)?;
    Ok(())
}

/// Esta pasta é a do Jarvis? (tem `data` com os comandos, ou com o modelo `comandos.padrao.json`
/// que vem no pacote baixado do GitHub.)
fn pasta_do_jarvis(p: &Path) -> bool {
    let data = p.join("data");
    data.join("comandos.json").exists() || data.join("comandos.padrao.json").exists()
}

/// Acha a pasta do Jarvis a partir do caminho do programa (ele mesmo e até 4 pastas acima).
pub fn achar_raiz(exe: &Path) -> Option<std::path::PathBuf> {
    exe.ancestors()
        .skip(1)
        .take(4)
        .find(|p| pasta_do_jarvis(p))
        .map(Path::to_path_buf)
}

/// Pasta do Jarvis (a que tem `data`, `whisper` e `piper`). Procura ao lado do
/// programa e nas pastas acima dele, então funciona em qualquer lugar do PC.
pub fn raiz() -> std::path::PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(r) = achar_raiz(&exe) {
            return r;
        }
        // Pacote sem `data` ainda: usa a pasta do programa. Nunca o caminho de quem compilou.
        if let Some(pai) = exe.parent() {
            return pai.to_path_buf();
        }
    }
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A frase contém "não", "nunca"...? Então nunca é executada.
pub fn tem_negacao(frase: &str) -> bool {
    normalizar(frase)
        .split_whitespace()
        .any(|p| NEGACOES.contains(&p))
}

/// minúsculas, sem acentos e sem pontuação
pub fn normalizar(texto: &str) -> String {
    let limpo: String = texto
        .to_lowercase()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    limpo.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Palavras inteiras + trigramas de letras (tolera erros de digitação).
fn termos(texto: &str) -> Vec<String> {
    let mut saida = Vec::new();
    for palavra in normalizar(texto).split_whitespace() {
        saida.push(format!("p:{palavra}"));
        let letras: Vec<char> = format!("^{palavra}$").chars().collect();
        for g in letras.windows(3) {
            saida.push(format!("g:{}", g.iter().collect::<String>()));
        }
    }
    saida
}

struct TfIdf {
    vocabulario: HashMap<String, usize>,
    idf: Vec<f64>,
}

impl TfIdf {
    fn treinar(frases: &[&str]) -> Self {
        let mut df: BTreeMap<String, usize> = BTreeMap::new();
        for frase in frases {
            let unicos: HashSet<String> = termos(frase).into_iter().collect();
            for t in unicos {
                *df.entry(t).or_insert(0) += 1;
            }
        }
        let n = frases.len() as f64;
        let mut vocabulario = HashMap::new();
        let mut idf = Vec::new();
        for (i, (termo, freq)) in df.into_iter().enumerate() {
            vocabulario.insert(termo, i);
            idf.push(((1.0 + n) / (1.0 + freq as f64)).ln() + 1.0);
        }
        TfIdf { vocabulario, idf }
    }

    fn vetorizar(&self, frase: &str) -> Array1<f64> {
        let mut v = Array1::<f64>::zeros(self.idf.len());
        for t in termos(frase) {
            if let Some(&i) = self.vocabulario.get(&t) {
                v[i] += 1.0;
            }
        }
        for (i, x) in v.iter_mut().enumerate() {
            *x *= self.idf[i];
        }
        let norma = v.dot(&v).sqrt();
        if norma > 0.0 {
            v /= norma;
        }
        v
    }

    fn cobertura(&self, frase: &str) -> f64 {
        let texto = normalizar(frase);
        let palavras: Vec<&str> = texto
            .split_whitespace()
            .filter(|p| !ENCHIMENTO.contains(p))
            .collect();
        if palavras.is_empty() {
            return 0.0;
        }
        let conhecidas = palavras
            .iter()
            .filter(|p| self.vocabulario.contains_key(&format!("p:{p}")))
            .count();
        conhecidas as f64 / palavras.len() as f64
    }
}

#[derive(Debug)]
pub struct Palpite {
    pub intencao: String,
    pub confianca: f64,
    cobertura: f64,
    pub negada: bool,
}

impl Palpite {
    /// Só devolve a intenção se for um comando com confiança acima do limiar.
    pub fn aceito(&self) -> Option<&str> {
        let ok = !self.negada
            && self.intencao != DESCONHECIDO
            && self.confianca > LIMIAR
            && self.cobertura >= COBERTURA_MINIMA;
        ok.then_some(self.intencao.as_str())
    }
}

pub struct Cerebro {
    tfidf: TfIdf,
    modelo: MultiFittedLogisticRegression<f64, usize>,
    nomes: Vec<String>,
}

impl Cerebro {
    pub fn treinar(dados: &Dataset) -> Res<Self> {
        let mut nomes = Vec::new();
        let mut frases: Vec<&str> = Vec::new();
        let mut rotulos = Vec::new();
        for (nome, exemplos) in dados {
            if exemplos.is_empty() {
                continue;
            }
            for e in exemplos {
                frases.push(e);
                rotulos.push(nomes.len());
            }
            nomes.push(nome.clone());
        }
        if nomes.len() < 3 {
            return Err("o dataset precisa de pelo menos 3 intenções com frases".into());
        }

        let tfidf = TfIdf::treinar(&frases);
        let mut x = Array2::<f64>::zeros((frases.len(), tfidf.idf.len()));
        for (i, frase) in frases.iter().enumerate() {
            x.row_mut(i).assign(&tfidf.vetorizar(frase));
        }
        let dataset = linfa::Dataset::new(x, Array1::from(rotulos));
        let modelo = MultiLogisticRegression::default()
            .alpha(ALPHA)
            .max_iterations(500)
            .fit(&dataset)?;

        Ok(Cerebro {
            tfidf,
            modelo,
            nomes,
        })
    }

    pub fn classificar(&self, frase: &str) -> Palpite {
        let v = self.tfidf.vetorizar(frase);
        let x = v.insert_axis(ndarray::Axis(0));
        let probs = self.modelo.predict_probabilities(&x);
        let (mut melhor, mut p) = (0, f64::MIN);
        for (i, &valor) in probs.row(0).iter().enumerate() {
            if valor > p {
                melhor = i;
                p = valor;
            }
        }
        let classe = self.modelo.classes()[melhor];
        Palpite {
            intencao: self.nomes[classe].clone(),
            confianca: p,
            cobertura: self.tfidf.cobertura(frase),
            negada: tem_negacao(frase),
        }
    }
}

#[cfg(test)]
mod testes {
    #[test]
    fn acha_a_pasta_do_pacote_baixado() {
        // pacote do GitHub: só existe data/comandos.padrao.json (comandos.json nasce no 1º uso)
        let base = std::env::temp_dir().join(format!("jarvis_raiz_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("Jarvis").join("data")).unwrap();
        std::fs::write(
            base.join("Jarvis")
                .join("data")
                .join("comandos.padrao.json"),
            "{}",
        )
        .unwrap();
        let exe = base.join("Jarvis").join("ouvir.exe");
        assert_eq!(achar_raiz(&exe), Some(base.join("Jarvis")));
        // pasta sem data: não inventa caminho
        assert_eq!(achar_raiz(&base.join("Outra").join("x.exe")), None);
        let _ = std::fs::remove_dir_all(&base);
    }

    use super::*;

    fn cerebro() -> Cerebro {
        let caminho = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/comandos.padrao.json");
        Cerebro::treinar(&carregar(&caminho).unwrap()).unwrap()
    }

    #[test]
    fn normaliza_acentos_e_pontuacao() {
        assert_eq!(normalizar("Que HORAS são?!"), "que horas sao");
    }

    #[test]
    fn reconhece_comandos() {
        let c = cerebro();
        for (frase, esperado) in [
            ("Abre a calculadora", "abrir_calculadora"),
            ("abrir navegador", "abrir_navegador"),
            ("que horas são?", "ver_hora"),
            ("que dia é hoje?", "ver_data"),
            ("qual a data de hoje", "ver_data"),
            ("que dia da semana é hoje", "ver_data"),
            ("boa noite que dia hoje", "ver_data"),
            ("desligar o computador", "desligar_pc"),
        ] {
            let p = c.classificar(frase);
            assert_eq!(p.aceito(), Some(esperado), "{frase}: {p:?}");
        }
    }

    #[test]
    fn nunca_executa_frase_negada() {
        let c = cerebro();
        for frase in [
            "não desligar o computador",
            "nunca desligue o pc",
            "não abre o navegador",
        ] {
            let p = c.classificar(frase);
            assert_eq!(p.aceito(), None, "{frase}: {p:?}");
        }
    }

    #[test]
    fn palavras_de_enchimento_nao_atrapalham() {
        let c = cerebro();
        let p = c.classificar("abra a calculadora pra mim");
        assert_eq!(p.aceito(), Some("abrir_calculadora"), "{p:?}");
    }

    #[test]
    fn aprende_frase_nova() {
        let caminho = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/comandos.padrao.json");
        let mut dados = carregar(&caminho).unwrap();
        let frase = "bora surfar na web";
        assert_eq!(
            Cerebro::treinar(&dados)
                .unwrap()
                .classificar(frase)
                .aceito(),
            None
        );
        dados.get_mut("abrir_navegador").unwrap().push(frase.into());
        let p = Cerebro::treinar(&dados).unwrap().classificar(frase);
        assert_eq!(p.aceito(), Some("abrir_navegador"), "{p:?}");
    }

    #[test]
    fn recusa_o_que_nao_e_comando() {
        let c = cerebro();
        for frase in ["", "xyzzy qwerty", "bom dia tudo bem", "gosto de pizza"] {
            let p = c.classificar(frase);
            assert_eq!(p.aceito(), None, "{frase}: {p:?}");
        }
    }
}

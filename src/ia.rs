//! Conversa com uma IA que roda NO SEU PC (Ollama, http://127.0.0.1:11434).
//!
//! Segurança e privacidade:
//! - só aceita endereço local (127.0.0.1 / localhost): nada sai do computador;
//! - a resposta da IA é apenas FALADA. Nunca vira comando, nunca é executada.

use serde_json::{json, Value};
use std::time::Duration;

/// Quantas mensagens anteriores a IA lembra (pergunta + resposta contam 2).
pub const MEMORIA: usize = 6;
/// Respostas longas demais cansam quando faladas.
pub const MAX_CARACTERES: usize = 420;

/// Só endereços da própria máquina.
pub fn endereco_local(url: &str) -> bool {
    ["http://127.0.0.1", "http://localhost", "http://[::1]"]
        .iter()
        .any(|p| {
            url.strip_prefix(p)
                .is_some_and(|resto| resto.is_empty() || resto.starts_with([':', '/']))
        })
}

/// Instruções fixas para a IA: curto, em português, sem formatação.
pub fn prompt_sistema(nome: &str, tratamento: &str, agora: &str) -> String {
    format!(
        "Você é o Jarvis, assistente de voz pessoal de {nome}, que roda no computador dele, \
         sem internet. Trate-o por \"{tratamento}\" de vez em quando. Responda sempre em \
         português do Brasil, em NO MÁXIMO duas frases curtas, porque sua resposta será \
         falada em voz alta. Não use listas, markdown, símbolos nem emojis. Se não souber \
         ou não tiver certeza, diga isso em vez de inventar. Você não consegue abrir \
         programas nem mexer no computador por conta própria. Agora: {agora}"
    )
}

/// Tira markdown e emojis, junta linhas e corta no fim de uma frase.
pub fn limpar_resposta(texto: &str, max: usize) -> String {
    let limpo: String = texto
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace() || ",.;:!?-()'\"%/".contains(*c))
        .collect();
    let limpo = limpo.split_whitespace().collect::<Vec<_>>().join(" ");
    if limpo.chars().count() <= max {
        return limpo;
    }
    let corte: String = limpo.chars().take(max).collect();
    match corte.rfind(['.', '!', '?']) {
        Some(i) if i > max / 3 => corte[..=i].to_string(),
        _ => format!("{}.", corte.trim_end_matches([' ', ',', ';', ':', '-'])),
    }
}

/// Pergunta ao modelo local. `historico`: (papel, texto) com papel "user" ou "assistant".
pub fn perguntar(
    endereco: &str,
    modelo: &str,
    sistema: &str,
    historico: &[(String, String)],
    pergunta: &str,
) -> Result<String, String> {
    if !endereco_local(endereco) {
        return Err(format!(
            "endereço recusado ({endereco}): por privacidade só uso a IA do próprio PC"
        ));
    }
    let mut mensagens = vec![json!({"role": "system", "content": sistema})];
    for (papel, texto) in historico {
        mensagens.push(json!({"role": papel, "content": texto}));
    }
    mensagens.push(json!({"role": "user", "content": pergunta}));
    let corpo = json!({
        "model": modelo,
        "messages": mensagens,
        "stream": false,
        "options": {"temperature": 0.5, "num_predict": 160}
    });

    let agente = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(120))
        .build();
    let url = format!("{}/api/chat", endereco.trim_end_matches('/'));
    let resposta = match agente.post(&url).send_json(corpo) {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => {
            return Err(format!(
                "o modelo '{modelo}' não está baixado. Rode no terminal: ollama pull {modelo}"
            ))
        }
        Err(ureq::Error::Status(codigo, r)) => {
            let detalhe = r.into_string().unwrap_or_default();
            return Err(format!("o Ollama respondeu erro {codigo}: {detalhe}"));
        }
        Err(e) => {
            return Err(format!(
                "não consegui falar com o Ollama ({e}). Ele está instalado e aberto?"
            ))
        }
    };
    let json: Value = resposta
        .into_json()
        .map_err(|e| format!("resposta ilegível do Ollama: {e}"))?;
    let texto = json["message"]["content"].as_str().unwrap_or("");
    Ok(limpar_resposta(texto, MAX_CARACTERES))
}

// ------------------------------------------------------------ internet (Wikipédia)

const PARAR: [&str; 38] = [
    "internet",
    "online",
    "wikipedia",
    "na",
    "no",
    "pesquise",
    "pesquisar",
    "pesquisa",
    "procure",
    "procurar",
    "busque",
    "buscar",
    "consulte",
    "sobre",
    "para",
    "por",
    "favor",
    "me",
    "diga",
    "fale",
    "fala",
    "diz",
    "quem",
    "e",
    "o",
    "a",
    "os",
    "as",
    "que",
    "um",
    "uma",
    "em",
    "pode",
    "poderia",
    "voce",
    "qual",
    "quais",
    "ai",
];

/// "quem é Pedro Álvares Cabral na internet" -> Some("pedro alvares cabral").
/// `Some("")` = pediu para pesquisar online, mas sem dizer o assunto.
/// Só vale quando você pede explicitamente: tem que mencionar internet, online ou
/// Wikipédia E começar com um pedido (pesquise..., quem é..., o que é...).
pub fn pedido_online(frase: &str) -> Option<String> {
    let n = crate::normalizar(frase);
    let p: Vec<&str> = n.split_whitespace().collect();
    if !p
        .iter()
        .any(|w| ["internet", "online", "wikipedia"].contains(w))
    {
        return None;
    }
    // O Whisper escreve "pesquisas", "pesquisei"...: vale qualquer forma desses verbos
    // nas 3 primeiras palavras ("por favor, pesquise...").
    let verbo = |w: &str| {
        ["pesquis", "procur", "busc", "consult"]
            .iter()
            .any(|v| w.starts_with(v))
    };
    // "ia cloud quem é, pesquise na internet": verbo no fim vale se a frase TERMINA pedindo
    // internet. "você tem acesso à internet para pesquisar" não vale (é uma pergunta).
    if p.contains(&"acesso") {
        return None;
    }
    let internet_no_fim = p
        .iter()
        .rev()
        .take(2)
        .any(|w| ["internet", "online", "wikipedia"].contains(w));
    let comeca_pedido = p.iter().take(3).any(|w| verbo(w))
        || (internet_no_fim && p.iter().any(|w| verbo(w)))
        || matches!(
            p.first().copied(),
            Some("quem" | "qual" | "quais" | "quando" | "onde")
        )
        || n.starts_with("o que ")
        || n.starts_with("me diga ")
        || n.starts_with("me fale ");
    if !comeca_pedido {
        return None;
    }
    let mut ini = 0;
    let mut fim = p.len();
    let parar = |w: &str| PARAR.contains(&w) || verbo(w);
    while ini < fim && parar(p[ini]) {
        ini += 1;
    }
    while fim > ini && parar(p[fim - 1]) {
        fim -= 1;
    }
    // verbo e palavras de ligação no meio ("pesquise", "na") saem; o assunto fica
    let termo = p[ini..fim]
        .iter()
        .filter(|w| !verbo(w) && !["internet", "online", "wikipedia"].contains(*w))
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    let mut p2: Vec<&str> = termo.split_whitespace().collect();
    while p2.last().is_some_and(|w| PARAR.contains(w)) {
        p2.pop();
    }
    // vazio = você pediu para pesquisar mas não disse o quê
    Some(p2.join(" "))
}

/// Tudo que não é letra/número vira %XX.
pub fn codificar(texto: &str) -> String {
    texto
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

pub fn url_wikipedia(termo: &str) -> String {
    format!(
        "https://pt.wikipedia.org/w/api.php?action=query&format=json&generator=search\
         &gsrsearch={}&gsrlimit=1&prop=extracts&exintro=1&explaintext=1&redirects=1",
        codificar(termo)
    )
}

/// Pega (título, texto) do primeiro resultado da resposta da Wikipédia.
pub fn extrair_wikipedia(json: &Value) -> Option<(String, String)> {
    let paginas = json["query"]["pages"].as_object()?;
    paginas.values().find_map(|p| {
        let titulo = p["title"].as_str()?.trim();
        let texto = p["extract"].as_str()?.trim();
        (!titulo.is_empty() && !texto.is_empty()).then(|| (titulo.to_string(), texto.to_string()))
    })
}

const TAVILY: &str = "https://api.tavily.com";

/// Busca na internet inteira pelo Tavily (chave gratuita, 1.000 buscas por mês).
/// Devolve (resposta pronta, se houver; trechos dos resultados).
/// O termo da busca vai para o Tavily, e só quando você pediu "na internet" E pôs a chave.
pub fn tavily(chave: &str, termo: &str) -> Result<(Option<String>, String), String> {
    tavily_em(TAVILY, chave, termo)
}

pub fn tavily_em(base: &str, chave: &str, termo: &str) -> Result<(Option<String>, String), String> {
    let agente = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(25))
        .user_agent("JarvisOffline/0.4 (assistente pessoal de voz)")
        .build();
    let corpo = json!({
        "query": termo,
        "max_results": 3,
        "include_answer": true,
        "search_depth": "basic"
    });
    let url = format!("{}/search", base.trim_end_matches('/'));
    let resposta = match agente
        .post(&url)
        .set("Authorization", &format!("Bearer {chave}"))
        .send_json(corpo)
    {
        Ok(r) => r,
        Err(ureq::Error::Status(401 | 403, _)) => {
            return Err("a chave do Tavily foi recusada: confira busca_chave no config.json".into())
        }
        Err(ureq::Error::Status(429 | 432 | 433, _)) => {
            return Err("o limite de buscas do mês do Tavily acabou".into())
        }
        Err(ureq::Error::Status(codigo, _)) => {
            return Err(format!("o Tavily respondeu erro {codigo}"))
        }
        Err(e) => return Err(format!("sem conexão com a internet ({e})")),
    };
    let json: Value = resposta
        .into_json()
        .map_err(|e| format!("resposta ilegível do Tavily: {e}"))?;
    Ok(extrair_tavily(&json))
}

/// Pega a resposta pronta (se houver) e os trechos dos resultados.
pub fn extrair_tavily(json: &Value) -> (Option<String>, String) {
    let resposta = json["answer"]
        .as_str()
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .map(String::from);
    let trechos: Vec<String> = json["results"]
        .as_array()
        .map(|rs| {
            rs.iter()
                .filter_map(|r| {
                    let conteudo = r["content"].as_str()?.trim();
                    let titulo = r["title"].as_str().unwrap_or("").trim();
                    (!conteudo.is_empty()).then(|| format!("{titulo}: {conteudo}"))
                })
                .collect()
        })
        .unwrap_or_default();
    (resposta, trechos.join("\n").chars().take(1500).collect())
}

/// Consulta a Wikipédia em português. Só é chamada quando você pede "na internet".
pub fn wikipedia(termo: &str) -> Result<(String, String), String> {
    let agente = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .user_agent("JarvisOffline/0.4 (assistente pessoal de voz)")
        .build();
    let json: Value = agente
        .get(&url_wikipedia(termo))
        .call()
        .map_err(|e| format!("sem conexão com a internet ({e})"))?
        .into_json()
        .map_err(|e| format!("resposta ilegível da Wikipédia: {e}"))?;
    let (titulo, texto) = extrair_wikipedia(&json)
        .ok_or_else(|| format!("não achei nada sobre \"{termo}\" na Wikipédia"))?;
    // o começo do artigo basta (e cabe fácil no modelo pequeno)
    Ok((titulo, texto.chars().take(1500).collect()))
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn entende_pedido_online() {
        let o = pedido_online;
        assert_eq!(
            o("Pesquise na internet Pedro Álvares Cabral").as_deref(),
            Some("pedro alvares cabral")
        );
        assert_eq!(
            o("quem é o Fernandinho na internet?").as_deref(),
            Some("fernandinho")
        );
        assert_eq!(o("o que é uma lixeira online").as_deref(), Some("lixeira"));
        assert_eq!(
            o("quem foi Santos Dumont na Wikipédia").as_deref(),
            Some("foi santos dumont")
        );
        // formas que o Whisper realmente escreveu
        assert_eq!(
            o("Pesquisas, Shuster na Internet").as_deref(),
            Some("shuster")
        );
        assert_eq!(
            o("Pesquisas, Equial Schuster, Internet").as_deref(),
            Some("equial schuster")
        );
        assert_eq!(
            o("por favor pesquise online Santos Dumont").as_deref(),
            Some("santos dumont")
        );
        // conversa comum sobre a internet NÃO dispara consulta
        assert_eq!(o("você tem acesso à internet?"), None);
        assert_eq!(o("pesquisar receita de bolo"), None);
        assert_eq!(o("pesquise na internet").as_deref(), Some(""));
        assert_eq!(o("Pesquisares, Internet").as_deref(), Some(""));
        assert_eq!(
            o("Aiya, Cloud, quem é? Pesquise na internet.").as_deref(),
            Some("aiya cloud")
        );
        assert_eq!(o("você tem acesso a internet para pesquisar"), None);
        assert_eq!(
            o("só estou testando, queria saber do acesso a internet"),
            None
        );
    }

    #[test]
    fn url_da_wikipedia_e_codificada() {
        let u = url_wikipedia("a&b ção");
        assert!(u.contains("gsrsearch=a%26b%20%C3%A7%C3%A3o&"), "{u}");
        assert!(u.starts_with("https://pt.wikipedia.org/"));
    }

    #[test]
    fn le_resposta_da_wikipedia() {
        let j: Value = serde_json::from_str(
            r#"{"query":{"pages":{"42":{"pageid":42,"title":"Pedro Álvares Cabral","extract":"Pedro Álvares Cabral foi um navegador."}}}}"#,
        )
        .unwrap();
        assert_eq!(
            extrair_wikipedia(&j),
            Some((
                "Pedro Álvares Cabral".into(),
                "Pedro Álvares Cabral foi um navegador.".into()
            ))
        );
        assert_eq!(
            extrair_wikipedia(&serde_json::json!({"batchcomplete": ""})),
            None
        );
    }

    #[test]
    fn tavily_com_servidor_falso() {
        let (url, h) = servidor(
            "200 OK",
            r#"{"answer":"Santos Dumont foi um inventor brasileiro.","results":[{"title":"Santos Dumont","url":"https://x","content":"Pioneiro da aviação."}]}"#,
        );
        let (resp, trechos) = tavily_em(&url, "tvly-teste", "santos dumont").unwrap();
        assert_eq!(
            resp.as_deref(),
            Some("Santos Dumont foi um inventor brasileiro.")
        );
        assert_eq!(trechos, "Santos Dumont: Pioneiro da aviação.");
        let recebido = h.join().unwrap();
        assert!(recebido.starts_with("POST /search"));
        assert!(recebido
            .to_lowercase()
            .contains("authorization: bearer tvly-teste"));
        assert!(recebido.contains("\"query\":\"santos dumont\""));
    }

    #[test]
    fn tavily_chave_errada_e_limite() {
        let (url, h) = servidor("401 Unauthorized", r#"{"detail":"no"}"#);
        let e = tavily_em(&url, "x", "q").unwrap_err();
        h.join().unwrap();
        assert!(e.contains("busca_chave"), "{e}");
        let (url, h) = servidor("429 Too Many Requests", "{}");
        let e = tavily_em(&url, "x", "q").unwrap_err();
        h.join().unwrap();
        assert!(e.contains("limite"), "{e}");
    }

    #[test]
    fn tavily_sem_resposta_pronta_usa_os_trechos() {
        let j: Value = serde_json::from_str(r#"{"answer":null,"results":[{"title":"A","content":"um"},{"title":"B","content":"dois"},{"content":""}]}"#).unwrap();
        assert_eq!(extrair_tavily(&j), (None, "A: um\nB: dois".to_string()));
    }

    #[test]
    fn so_aceita_endereco_do_proprio_pc() {
        assert!(endereco_local("http://127.0.0.1:11434"));
        assert!(endereco_local("http://localhost:11434"));
        assert!(endereco_local("http://localhost"));
        assert!(!endereco_local("http://localhost.evil.com"));
        assert!(!endereco_local("http://127.0.0.1.evil.com:11434"));
        assert!(!endereco_local("https://api.openai.com"));
        assert!(!endereco_local("http://192.168.0.10:11434"));
    }

    #[test]
    fn recusa_endereco_de_fora_sem_conectar() {
        let r = perguntar("https://api.exemplo.com", "m", "s", &[], "oi");
        assert!(r.unwrap_err().contains("recusado"));
    }

    #[test]
    fn limpa_markdown_emoji_e_corta_em_frase() {
        assert_eq!(
            limpar_resposta("**Olá!** 😀\n\n- Tudo bem?\n`código`", 100),
            "Olá! - Tudo bem? código"
        );
        let longa = "Primeira frase completa. Segunda frase bem maior que o limite todo.";
        assert_eq!(limpar_resposta(longa, 40), "Primeira frase completa.");
        assert_eq!(
            limpar_resposta("sem pontuacao nenhuma aqui", 10),
            "sem pontua."
        );
    }

    /// Servidor falso que imita o Ollama e guarda o que recebeu.
    fn servidor(status: &str, corpo: &str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = listener.local_addr().unwrap().port();
        let (status, corpo) = (status.to_string(), corpo.to_string());
        let h = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = Vec::new();
            let mut tmp = [0u8; 1024];
            loop {
                let n = s.read(&mut tmp).unwrap();
                buf.extend_from_slice(&tmp[..n]);
                let txt = String::from_utf8_lossy(&buf).to_string();
                if let Some(i) = txt.find("\r\n\r\n") {
                    let tam: usize = txt[..i]
                        .lines()
                        .find_map(|l| {
                            l.to_lowercase()
                                .strip_prefix("content-length:")
                                .map(str::to_string)
                        })
                        .and_then(|v| v.trim().parse().ok())
                        .unwrap_or(0);
                    if buf.len() >= i + 4 + tam {
                        break;
                    }
                }
            }
            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corpo}",
                corpo.len()
            );
            s.write_all(resp.as_bytes()).unwrap();
            String::from_utf8_lossy(&buf).to_string()
        });
        (format!("http://127.0.0.1:{porta}"), h)
    }

    #[test]
    fn conversa_com_servidor_falso() {
        let (url, h) = servidor(
            "200 OK",
            r#"{"message":{"role":"assistant","content":"**Pedro Álvares Cabral**, em 1500. 🙂"}}"#,
        );
        let hist = vec![("user".to_string(), "oi".to_string())];
        let r = perguntar(
            &url,
            "qwen2.5:3b",
            "seja breve",
            &hist,
            "quem descobriu o brasil",
        )
        .unwrap();
        assert_eq!(r, "Pedro Álvares Cabral, em 1500.");
        let recebido = h.join().unwrap();
        assert!(recebido.starts_with("POST /api/chat"));
        assert!(recebido.contains("\"model\":\"qwen2.5:3b\""));
        assert!(recebido.contains("\"stream\":false"));
        assert!(recebido.contains("quem descobriu o brasil"));
        assert!(recebido.contains("seja breve"));
    }

    #[test]
    fn modelo_nao_baixado_explica_o_que_fazer() {
        let (url, h) = servidor("404 Not Found", r#"{"error":"model not found"}"#);
        let e = perguntar(&url, "qwen2.5:3b", "s", &[], "oi").unwrap_err();
        h.join().unwrap();
        assert!(e.contains("ollama pull qwen2.5:3b"), "{e}");
    }

    #[test]
    fn ollama_desligado_da_erro_claro() {
        // porta fechada
        let e = perguntar("http://127.0.0.1:9", "m", "s", &[], "oi").unwrap_err();
        assert!(e.contains("Ollama"), "{e}");
    }
}

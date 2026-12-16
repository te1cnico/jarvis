//! Aviso de versão nova: ao abrir, confere a última "release" do projeto no GitHub.
//!
//! Só LÊ um número de versão. Não baixa nada, não instala nada e não executa nada:
//! quem atualiza é você, baixando o .zip da página mostrada na tela.
//! Pode ser desligado com `"verificar_atualizacao": false` no config.json.

use serde_json::Value;
use std::time::Duration;

/// Repositório padrão (dono/nome). Troque pelo seu antes de publicar.
pub const REPOSITORIO_PADRAO: &str = "te1cnico/jarvis";

/// Texto-modelo que nunca é um repositório de verdade.
const MODELO: &str = "SEU-USUARIO";

const API: &str = "https://api.github.com";

#[derive(Debug, PartialEq, Eq)]
pub struct Nova {
    pub versao: String,
    /// Página para baixar (montada por nós, nunca copiada da resposta).
    pub pagina: String,
}

pub fn versao_atual() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// "dono/nome" com letras, números, "-", "_" e "." (e ainda não trocado pelo padrão).
pub fn repositorio_valido(repo: &str) -> bool {
    let mut partes = repo.split('/');
    let (Some(dono), Some(nome), None) = (partes.next(), partes.next(), partes.next()) else {
        return false;
    };
    let ok = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    ok(dono) && ok(nome) && !repo.contains(MODELO)
}

/// "v0.5.0" -> (0, 5, 0). Aceita só números separados por ponto.
fn numeros(v: &str) -> Option<Vec<u64>> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    if v.is_empty() {
        return None;
    }
    v.split('.').map(|p| p.parse().ok()).collect()
}

/// `nova` é maior que `atual`?
pub fn eh_mais_nova(nova: &str, atual: &str) -> bool {
    let (Some(mut a), Some(mut b)) = (numeros(nova), numeros(atual)) else {
        return false;
    };
    let tam = a.len().max(b.len());
    a.resize(tam, 0);
    b.resize(tam, 0);
    a > b
}

pub fn pagina_de_downloads(repo: &str) -> String {
    format!("https://github.com/{repo}/releases/latest")
}

/// Confere online. `Ok(None)`: já está na última versão.
pub fn verificar(repo: &str, atual: &str) -> Result<Option<Nova>, String> {
    verificar_em(API, repo, atual)
}

pub fn verificar_em(base: &str, repo: &str, atual: &str) -> Result<Option<Nova>, String> {
    if !repositorio_valido(repo) {
        return Err("repositório não configurado".into());
    }
    let agente = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(5))
        .user_agent(&format!("JarvisOffline/{atual}"))
        .build();
    let url = format!(
        "{}/repos/{repo}/releases/latest",
        base.trim_end_matches('/')
    );
    let resposta = agente
        .get(&url)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(404, _) => "ainda não há versão publicada".to_string(),
            ureq::Error::Status(c, _) => format!("o GitHub respondeu erro {c}"),
            e => format!("sem conexão ({e})"),
        })?;
    let json: Value = resposta
        .into_json()
        .map_err(|e| format!("resposta ilegível: {e}"))?;
    let tag = json["tag_name"].as_str().unwrap_or("").trim();
    if numeros(tag).is_none() {
        return Err("versão ilegível na resposta".into());
    }
    if eh_mais_nova(tag, atual) {
        Ok(Some(Nova {
            versao: tag.trim_start_matches(['v', 'V']).to_string(),
            pagina: pagina_de_downloads(repo),
        }))
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn servidor(status: &str, corpo: &str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = listener.local_addr().unwrap().port();
        let (status, corpo) = (status.to_string(), corpo.to_string());
        let h = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = Vec::new();
            let mut tmp = [0u8; 1024];
            while !String::from_utf8_lossy(&buf).contains("\r\n\r\n") {
                let n = s.read(&mut tmp).unwrap();
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&tmp[..n]);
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
    fn compara_versoes() {
        assert!(eh_mais_nova("v0.5.0", "0.4.0"));
        assert!(eh_mais_nova("0.10.0", "0.9.9"));
        assert!(eh_mais_nova("1.0", "0.9.9"));
        assert!(!eh_mais_nova("0.4.0", "0.4.0"));
        assert!(!eh_mais_nova("v0.4.0", "0.4.0"));
        assert!(!eh_mais_nova("0.3.9", "0.4.0"));
        assert!(!eh_mais_nova("beta", "0.4.0"));
        assert!(!eh_mais_nova("0.5.0; rm -rf", "0.4.0"));
    }

    #[test]
    fn valida_repositorio() {
        assert!(repositorio_valido("ezequiel/jarvis"));
        assert!(repositorio_valido("a-b_c.d/jarvis.rs"));
        assert!(repositorio_valido(REPOSITORIO_PADRAO));
        assert!(!repositorio_valido("SEU-USUARIO/jarvis"));
        assert!(!repositorio_valido(""));
        assert!(!repositorio_valido("so-um-nome"));
        assert!(!repositorio_valido("a/b/c"));
        assert!(!repositorio_valido("../jarvis"));
        assert!(!repositorio_valido("a/b c"));
        assert!(!repositorio_valido("a/b?x=1"));
    }

    #[test]
    fn avisa_quando_ha_versao_nova() {
        let (base, h) = servidor(
            "200 OK",
            r#"{"tag_name":"v9.0.0","html_url":"https://malicioso.example/x"}"#,
        );
        let nova = verificar_em(&base, "ana/jarvis", "0.4.0").unwrap().unwrap();
        assert_eq!(nova.versao, "9.0.0");
        // o endereço é montado por nós, nunca copiado da resposta
        assert_eq!(nova.pagina, "https://github.com/ana/jarvis/releases/latest");
        let pedido = h.join().unwrap();
        assert!(pedido.starts_with("GET /repos/ana/jarvis/releases/latest "));
    }

    #[test]
    fn nao_avisa_se_ja_esta_atualizado() {
        let (base, _h) = servidor("200 OK", r#"{"tag_name":"v0.4.0"}"#);
        assert_eq!(verificar_em(&base, "ana/jarvis", "0.4.0").unwrap(), None);
    }

    #[test]
    fn erros_nao_derrubam_nada() {
        let (base, _h) = servidor("404 Not Found", r#"{"message":"Not Found"}"#);
        assert!(verificar_em(&base, "ana/jarvis", "0.4.0")
            .unwrap_err()
            .contains("ainda não há"));
        let (base, _h) = servidor("200 OK", r#"{"tag_name":"lixo"}"#);
        assert!(verificar_em(&base, "ana/jarvis", "0.4.0").is_err());
        assert!(verificar_em("http://127.0.0.1:1", "ana/jarvis", "0.4.0").is_err());
        assert!(verificar_em("http://127.0.0.1:1", "SEU-USUARIO/jarvis", "0.4.0").is_err());
    }
}

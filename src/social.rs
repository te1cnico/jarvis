//! Cumprimentos.

use crate::normalizar;

const RESTO_OK: [&str; 6] = ["tudo", "bem", "computador", "ia", "jarvis", "ai"];

const UNIDADES: [&str; 20] = [
    "zero",
    "um",
    "dois",
    "três",
    "quatro",
    "cinco",
    "seis",
    "sete",
    "oito",
    "nove",
    "dez",
    "onze",
    "doze",
    "treze",
    "quatorze",
    "quinze",
    "dezesseis",
    "dezessete",
    "dezoito",
    "dezenove",
];
const DEZENAS: [&str; 10] = [
    "",
    "",
    "vinte",
    "trinta",
    "quarenta",
    "cinquenta",
    "sessenta",
    "setenta",
    "oitenta",
    "noventa",
];
const MESES: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];
const SEMANA: [&str; 7] = [
    "segunda-feira",
    "terça-feira",
    "quarta-feira",
    "quinta-feira",
    "sexta-feira",
    "sábado",
    "domingo",
];

/// 0 a 99 por extenso. `feminino`: "uma" e "duas" (para "horas").
fn por_extenso(n: u32, feminino: bool) -> String {
    let unidade = |u: u32| -> String {
        match (u, feminino) {
            (1, true) => "uma".into(),
            (2, true) => "duas".into(),
            _ => UNIDADES[u as usize].into(),
        }
    };
    if n < 20 {
        unidade(n)
    } else if n.is_multiple_of(10) {
        DEZENAS[(n / 10) as usize].into()
    } else {
        format!("{} e {}", DEZENAS[(n / 10) as usize], unidade(n % 10))
    }
}

/// Ano de 2000 a 2099 por extenso ("dois mil e vinte e seis").
fn ano_falado(ano: u32) -> String {
    match ano {
        2000 => "dois mil".into(),
        2001..=2099 => format!("dois mil e {}", por_extenso(ano - 2000, false)),
        _ => ano.to_string(),
    }
}

/// `dia_semana`: 0 = segunda ... 6 = domingo.
/// 15/12/2026 -> "Hoje é terça-feira, quinze de dezembro de dois mil e vinte e seis."
pub fn data_falada(dia_semana: u32, dia: u32, mes: u32, ano: u32) -> String {
    let dia_txt = if dia == 1 {
        "primeiro".to_string()
    } else {
        por_extenso(dia, false)
    };
    format!(
        "Hoje é {}, {} de {} de {}.",
        SEMANA[(dia_semana % 7) as usize],
        dia_txt,
        MESES[((mes + 11) % 12) as usize],
        ano_falado(ano)
    )
}

/// 13h17 -> "Agora são treze horas e dezessete minutos." (escrito para ser falado)
pub fn hora_falada(hora: u32, minuto: u32) -> String {
    match (hora, minuto) {
        (0, 0) => return "Agora é meia-noite.".into(),
        (12, 0) => return "Agora é meio-dia.".into(),
        _ => {}
    }
    let (verbo, horas) = match hora {
        0 => ("é", "zero hora".to_string()),
        1 => ("é", "uma hora".to_string()),
        h => ("são", format!("{} horas", por_extenso(h, true))),
    };
    match minuto {
        0 => format!("Agora {verbo} {horas} em ponto."),
        1 => format!("Agora {verbo} {horas} e um minuto."),
        m => format!("Agora {verbo} {horas} e {} minutos.", por_extenso(m, false)),
    }
}

fn do_horario(hora: u32) -> &'static str {
    match hora {
        5..=11 => "Bom dia",
        12..=17 => "Boa tarde",
        _ => "Boa noite",
    }
}

/// "bom dia" -> "Bom dia, Ezequiel! O que vamos fazer hoje?"
/// "oi" -> usa o cumprimento do horário. Frases com outros pedidos não contam.
pub fn responder(frase: &str, chamar: &str, hora: u32, pergunta: &str) -> Option<String> {
    let texto = normalizar(frase);
    let p: Vec<&str> = texto.split_whitespace().collect();
    let (cumprimento, usadas) = match (*p.first()?, p.get(1).copied()) {
        ("bom", Some("dia")) => ("Bom dia", 2),
        ("boa", Some("tarde")) => ("Boa tarde", 2),
        ("boa", Some("noite")) => ("Boa noite", 2),
        ("oi" | "ola" | "opa", _) => (do_horario(hora), 1),
        ("e", Some("ai")) => (do_horario(hora), 2),
        _ => return None,
    };
    p[usadas..]
        .iter()
        .all(|w| RESTO_OK.contains(w))
        .then(|| format!("{cumprimento}, {chamar}! {pergunta}"))
}

#[cfg(test)]
mod testes {
    use super::data_falada;

    #[test]
    fn data_por_extenso() {
        assert_eq!(
            data_falada(1, 15, 12, 2026),
            "Hoje é terça-feira, quinze de dezembro de dois mil e vinte e seis."
        );
        assert_eq!(
            data_falada(6, 1, 1, 2030),
            "Hoje é domingo, primeiro de janeiro de dois mil e trinta."
        );
    }

    use super::*;

    #[test]
    fn cumprimenta_pelo_que_foi_dito() {
        assert_eq!(
            responder("Bom dia!", "Ezequiel", 15, "O que vamos fazer hoje?").unwrap(),
            "Bom dia, Ezequiel! O que vamos fazer hoje?"
        );
        assert!(responder("boa tarde tudo bem", "Ezequiel", 9, "?")
            .unwrap()
            .starts_with("Boa tarde"));
    }

    #[test]
    fn oi_usa_o_horario() {
        assert!(responder("oi", "Ezequiel", 9, "?")
            .unwrap()
            .starts_with("Bom dia"));
        assert!(responder("olá", "senhor", 20, "?")
            .unwrap()
            .starts_with("Boa noite"));
    }

    #[test]
    fn hora_por_extenso() {
        assert_eq!(
            hora_falada(13, 17),
            "Agora são treze horas e dezessete minutos."
        );
        assert_eq!(hora_falada(1, 3), "Agora é uma hora e três minutos.");
        assert_eq!(
            hora_falada(2, 21),
            "Agora são duas horas e vinte e um minutos."
        );
        assert_eq!(hora_falada(9, 0), "Agora são nove horas em ponto.");
        assert_eq!(hora_falada(0, 0), "Agora é meia-noite.");
        assert_eq!(hora_falada(12, 0), "Agora é meio-dia.");
        assert_eq!(hora_falada(0, 5), "Agora é zero hora e cinco minutos.");
        assert_eq!(
            hora_falada(21, 1),
            "Agora são vinte e uma horas e um minuto."
        );
        assert_eq!(
            hora_falada(23, 59),
            "Agora são vinte e três horas e cinquenta e nove minutos."
        );
    }

    #[test]
    fn ignora_pedidos() {
        assert_eq!(responder("oi abre o steam", "Ezequiel", 9, "?"), None);
        assert_eq!(responder("abre a calculadora", "Ezequiel", 9, "?"), None);
        assert_eq!(responder("", "Ezequiel", 9, "?"), None);
    }
}

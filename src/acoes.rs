//! Ações do PC. Somente o que está nesta lista fixa é executado: a frase
//! falada ou digitada nunca é enviada ao terminal.

use crate::fala::falar;
use std::process::Command;

fn rodar(programa: &str, args: &[&str]) {
    if let Err(e) = Command::new(programa).args(args).spawn() {
        println!("Não consegui abrir '{programa}': {e}");
    }
}

/// `confirmar` é chamada antes de qualquer ação perigosa.
pub fn executar(intencao: &str, confirmar: impl Fn(&str) -> bool, voz: bool) {
    let win = cfg!(target_os = "windows");
    let mac = cfg!(target_os = "macos");
    match intencao {
        "abrir_navegador" => {
            let url = "https://www.google.com";
            if win {
                rodar("cmd", &["/C", "start", "", url]);
            } else if mac {
                rodar("open", &[url]);
            } else {
                rodar("xdg-open", &[url]);
            }
        }
        "abrir_calculadora" => {
            if win {
                rodar("calc", &[]);
            } else if mac {
                rodar("open", &["-a", "Calculator"]);
            } else {
                rodar("gnome-calculator", &[]);
            }
        }
        "abrir_bloco_de_notas" => {
            if win {
                rodar("notepad", &[]);
            } else if mac {
                rodar("open", &["-a", "TextEdit"]);
            } else {
                rodar("gedit", &[]);
            }
        }
        "abrir_arquivos" => {
            if win {
                rodar("explorer", &["."]);
            } else if mac {
                rodar("open", &["."]);
            } else {
                rodar("xdg-open", &["."]);
            }
        }
        "ver_hora" => {
            use chrono::Timelike;
            let agora = chrono::Local::now();
            falar(
                &crate::social::hora_falada(agora.hour(), agora.minute()),
                voz,
            );
        }
        "ver_data" => {
            use chrono::Datelike;
            let hoje = chrono::Local::now();
            falar(
                &crate::social::data_falada(
                    hoje.weekday().num_days_from_monday(),
                    hoje.day(),
                    hoje.month(),
                    hoje.year() as u32,
                ),
                voz,
            );
        }
        "desligar_pc" => {
            if !confirmar("Tem certeza que quer DESLIGAR o computador?") {
                println!("Cancelado.");
            } else if win {
                println!("Desligando em 30s. Para cancelar: shutdown /a");
                rodar("shutdown", &["/s", "/t", "30"]);
            } else if mac {
                rodar(
                    "osascript",
                    &["-e", "tell app \"System Events\" to shut down"],
                );
            } else {
                rodar("systemctl", &["poweroff"]);
            }
        }
        outra => println!("Entendi '{outra}', mas ainda não há ação programada para isso."),
    }
}

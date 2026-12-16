//! Modo texto: `cargo run --release`

use jarvis::terminal::{ler, Assistente};
use jarvis::Res;

fn main() -> Res<()> {
    let mut ia = Assistente::iniciar()?;
    println!("IA pronta, 100% offline. Digite um comando ou 'sair'.");
    ia.avisar_atualizacao();

    while let Some(frase) = ler("\nVocê: ") {
        if frase.is_empty() {
            continue;
        }
        if frase.eq_ignore_ascii_case("sair") {
            break;
        }
        if frase.eq_ignore_ascii_case("apps") {
            ia.listar();
            continue;
        }
        ia.tratar(&frase, true)?;
    }
    Ok(())
}

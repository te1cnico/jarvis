use jarvis::*;
use std::path::Path;
fn main() -> Res<()> {
    let c = Cerebro::treinar(&carregar(Path::new("data/comandos.padrao.json"))?)?;
    for f in [
        "abre a calculadora",
        "abrir navegador",
        "que horas são?",
        "desligar o computador",
        "abre o bloco de notas",
        "mostra meus arquivos",
        "abra a calculadora pra mim",
        "pode abrir o chrome",
        "me diga que horas são",
        "desliga o computador agora",
        "quero ver minhas pastas",
        "abrir o notepad",
        "abre a calculdora",
        "abre a porta",
        "desliga a televisão",
        "que dia é hoje",
        "me conta uma história",
        "eu gosto de computador",
        "não desligar o computador",
        "quanto custa uma calculadora",
    ] {
        let p = c.classificar(f);
        println!(
            "{f:35} {:22} {:5.1}% {}",
            p.intencao,
            p.confianca * 100.0,
            if p.aceito().is_some() {
                "EXECUTA"
            } else {
                "recusa"
            }
        );
    }
    Ok(())
}

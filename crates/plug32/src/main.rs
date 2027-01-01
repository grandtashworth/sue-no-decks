//! `sue-no-decks-plug32 FILE.dll`: opens one old Windows plugin and does what each line says.
//!
//! A DLL is machine code and a list of the functions it wants from Windows. pe.rs puts the code in
//! memory where it belongs, win.rs has the functions, vst.rs talks to the plugin. A function that
//! isn't there says its name when it is called, so what is missing is known and never guessed.

mod crt;
mod pe;
mod vst;
mod win;

fn main() {
    let file = std::env::args().nth(1).unwrap_or_default();
    match std::fs::read(&file) {
        Ok(b) => vst::serve(&file, b),
        Err(e) => win::fail(&format!("{file} can't be read: {e}")),
    }
}

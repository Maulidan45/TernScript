//! Native CI probe for ephemeral synthetic fixtures; never print file bytes.
#[cfg(windows)]
fn main() {
    let path = std::env::args_os().nth(1).expect("fixture path");
    match tern_win_private::read_private_file(std::path::Path::new(&path), 65) {
        Ok(bytes) if bytes.len() == 64 => println!("PASS native owner-only credential read"),
        Ok(_) => {
            eprintln!("unexpected fixture length");
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("credential policy denied synthetic fixture: {e}");
            std::process::exit(1);
        }
    }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows fixture probe only");
}

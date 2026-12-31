#[path = "state.rs"]
mod state;
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        let mut fields = line.split(',');
        let source = fields.next().and_then(|v| v.parse().ok());
        let task = fields.next().and_then(|v| v.parse().ok());
        let result = match (source, task, fields.next()) {
            (Some(source), Some(task), None) => state::pawko_route(source, task),
            _ => 0,
        };
        writeln!(stdout, "{result}")?;
        stdout.flush()?;
    }
    Ok(())
}

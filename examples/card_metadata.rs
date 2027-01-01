//! Export browser metadata without embedding a running game or replay.
fn main() -> Result<(), serde_json::Error> {
    serde_json::to_writer(std::io::stdout().lock(), sorcery_engine::cards::catalogue())
}
